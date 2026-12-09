//! 윈도우 ConPTY 위의 대화형 pwsh가 입력을 받는지 가른다(#1151). 깨비 앱 없이 bt-term만으로 재현되는지 보는 진단 시험이다.
//! CI에서 앱을 띄운 시험은 pwsh가 곧바로 끝나거나 프롬프트만 되풀이했다. 여기서는 같은 일을 셋으로 나눠 본다:
//!   raw-plain      portable-pty만, ConPTY의 질의(ESC[6n)에 답하지 않음
//!   raw-answers    portable-pty만, ESC[6n에 ESC[1;1R로 답함
//!   session        bt-term의 Session(깨비가 쓰는 길)
//!   session-env    Session + 깨비 스모크처럼 USERPROFILE·APPDATA·LOCALAPPDATA·TEMP를 임시 폴더로 바꾼 환경
//! 결과와 받은 바이트(이스케이프를 보이게)를 eprintln!으로 남긴다(`cargo test -- --nocapture`, CI 로그에서 본다).
//! pwsh가 없으면 건너뛰지만 BT_REQUIRE_PWSH가 있으면 실패다. 사용자 프로필이 결과를 바꾸지 않게 `-NoProfile`만 쓴다.
#![cfg(windows)]

use std::io::{Read, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use bt_core::Theme;
use bt_term::{GridSize, Session, SessionEvent, SpawnOptions};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

fn pwsh() -> Option<String> {
    let name = std::env::var("BT_TEST_PWSH")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "pwsh".into());
    let ok = std::process::Command::new(&name)
        .args(["-NoProfile", "-NonInteractive", "-Command", "exit 0"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok && std::env::var_os("BT_REQUIRE_PWSH").is_some() {
        panic!("BT_REQUIRE_PWSH가 있는데 pwsh({name})를 띄우지 못했다");
    }
    ok.then_some(name)
}

/// 이스케이프를 보이게 한 앞·뒤 조각
fn show(bytes: &[u8], head: usize, tail: usize) -> String {
    let esc = |b: &[u8]| {
        let mut s = String::new();
        for &c in b {
            match c {
                0x1b => s.push_str("<ESC>"),
                b'\r' => s.push_str("<CR>"),
                b'\n' => s.push_str("<LF>\n"),
                7 => s.push_str("<BEL>"),
                0x20..=0x7e => s.push(c as char),
                _ => s.push_str(&format!("<{c:02x}>")),
            }
        }
        s
    };
    if bytes.len() <= head + tail {
        esc(bytes)
    } else {
        format!(
            "{}\n...({}바이트 생략)...\n{}",
            esc(&bytes[..head]),
            bytes.len() - head - tail,
            esc(&bytes[bytes.len() - tail..])
        )
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// portable-pty만으로 pwsh를 띄워 `1+41`을 치고 `42`가 나오는지. `answer_dsr`이면 ESC[6n에 답한다
fn raw_case(pwsh: &str, answer_dsr: bool) -> bool {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut cmd = CommandBuilder::new(pwsh);
    cmd.args(["-NoLogo", "-NoProfile"]);
    cmd.env("TERM", "xterm-256color");
    let mut child = pair.slave.spawn_command(cmd).unwrap();
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().unwrap();
    let writer = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
    let got = Arc::new(Mutex::new(Vec::<u8>::new()));
    let (g, w) = (got.clone(), writer.clone());
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut answered = 0;
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            let mut v = g.lock().unwrap();
            v.extend_from_slice(&buf[..n]);
            if answer_dsr {
                let asked = v.windows(4).filter(|x| *x == b"\x1b[6n").count();
                while answered < asked {
                    answered += 1;
                    let _ = w.lock().unwrap().write_all(b"\x1b[1;1R");
                }
            }
        }
    });
    std::thread::sleep(Duration::from_secs(4));
    let started = got.lock().unwrap().len();
    let exited_early = child.try_wait().ok().flatten();
    writer.lock().unwrap().write_all(b"1+41\r").unwrap();
    let start = Instant::now();
    let mut ok = false;
    while start.elapsed() < Duration::from_secs(10) {
        {
            let v = got.lock().unwrap();
            if contains(&v[started.min(v.len())..], b"42") {
                ok = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let v = got.lock().unwrap().clone();
    eprintln!(
        "[raw answer_dsr={answer_dsr}] 입력 전 {started}바이트, 입력 전에 끝남={exited_early:?}, 42={ok}, DSR 질의 {}번\n{}",
        v.windows(4).filter(|x| *x == b"\x1b[6n").count(),
        show(&v, 700, 500)
    );
    let _ = child.kill();
    ok
}

/// `during`은 spawn 직후(셸이 시작하는 동안), `after_start`는 시작을 기다린 뒤 입력 직전에 부른다
fn session_case(
    label: &str,
    pwsh: &str,
    env: Vec<(String, String)>,
    during: impl Fn(&Session),
    after_start: impl Fn(&Session),
    cwd: Option<std::path::PathBuf>,
    no_profile: bool,
) -> bool {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let sink = Arc::new(move |e: SessionEvent| {
        let _ = tx.lock().unwrap().send(e);
    });
    let o = SpawnOptions {
        program: Some(pwsh.into()),
        args: if no_profile {
            vec!["-NoLogo".into(), "-NoProfile".into()]
        } else {
            vec!["-NoLogo".into()]
        },
        env,
        cwd,
        ..Default::default()
    };
    let session = Session::spawn(o, GridSize::new(80, 24), Theme::default(), sink).unwrap();
    during(&session);
    std::thread::sleep(Duration::from_secs(4));
    after_start(&session);
    std::thread::sleep(Duration::from_millis(500));
    let mut exited = None;
    while let Ok(e) = rx.try_recv() {
        if let SessionEvent::Exited(c) = e {
            exited = Some(c);
        }
    }
    let before = session.plain_text(true);
    session.write(b"1+41\r");
    let start = Instant::now();
    let mut ok = false;
    while start.elapsed() < Duration::from_secs(10) {
        let t = session.plain_text(true);
        if t.trim_start().len() > before.trim_start().len() && t.matches("42").count() > before.matches("42").count() {
            ok = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let after = session.plain_text(true);
    eprintln!(
        "[{label}] 입력 전에 끝남={exited:?}, 42={ok}, 화면 줄 {}\n--- 입력 전 화면 ---\n{before}\n--- 입력 뒤 화면 ---\n{after}\n---",
        after.lines().count()
    );
    ok
}

#[test]
fn interactive_pwsh_takes_input_over_conpty() {
    let Some(pwsh) = pwsh() else { return };
    // 정보 먼저: 비대화형 한 줄(pwsh가 ConPTY 아래에서 콘솔을 어떻게 보는지)
    let tmp = std::env::temp_dir().join(format!("kk-pwsh1151-{}", std::process::id()));
    for d in ["home", "appdata", "localappdata", "tmp"] {
        std::fs::create_dir_all(tmp.join(d)).unwrap();
    }
    let isolated: Vec<(String, String)> = [
        ("USERPROFILE", "home"),
        ("HOME", "home"),
        ("APPDATA", "appdata"),
        ("LOCALAPPDATA", "localappdata"),
        ("TEMP", "tmp"),
        ("TMP", "tmp"),
    ]
    .iter()
    .map(|(k, d)| (k.to_string(), tmp.join(d).to_string_lossy().into_owned()))
    .collect();
    // 앱이 하는 일을 하나씩 얹어 본다(앱 코드에서 찾은 그대로): 포커스 보고(app.rs `WindowEvent::Focused`: 켠 프로그램에는 ESC[I / ESC[O),
    // 창이 만들어진 뒤 실제 칸 크기로 resize(`resize_all`), 극단 크기
    let focus = |s: &Session| {
        eprintln!("[focus] 1004 켜짐={}", s.modes().focus_events);
        for _ in 0..3 {
            s.write(b"\x1b[I");
            s.write(b"\x1b[O");
        }
        s.write(b"\x1b[I");
    };
    let resize = |s: &Session| {
        s.resize(GridSize::new(118, 31));
        s.resize(GridSize::new(117, 30));
    };
    let tiny = |s: &Session| {
        s.resize(GridSize::new(2, 1));
        s.resize(GridSize::new(80, 24));
    };
    let nothing = |_: &Session| {};
    // raw-plain은 ConPTY의 `ESC[6n`(INHERIT_CURSOR)에 답하지 않으면 멈춘다는 것을 보이는 기대된 실패다: 통과 여부를 요약에서 뺀다
    let plain = raw_case(&pwsh, false);
    eprintln!(
        "raw-plain(답하지 않으면 멈춤이 예상): {}",
        if plain {
            "42가 나옴(예상과 다름)"
        } else {
            "멈춤(예상대로)"
        }
    );
    // 앱이 칸마다 넘기는 것 그대로: `Program Files` 같은 공백 든 전체 경로 프로그램, 작업 폴더(홈), BT_SOCKET·BT_TAB_ID
    // (`spawn_pane`), 설정 env. 프로그램 경로는 PATH에서 찾은 전체 경로다
    let full = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join("pwsh.exe"))
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| pwsh.clone());
    eprintln!("[appenv] 프로그램 전체 경로: {full}");
    let appenv: Vec<(String, String)> = vec![
        (
            "BT_SOCKET".into(),
            tmp.join("home").join("1234.sock").to_string_lossy().into_owned(),
        ),
        ("BT_TAB_ID".into(), "1".into()),
        ("BT_SHELL_FEATURES".into(), "cursor,title,path".into()),
    ];
    let results = [
        ("raw-answers", raw_case(&pwsh, true)),
        (
            "session",
            session_case("session", &pwsh, vec![], nothing, nothing, None, true),
        ),
        (
            "session-env",
            session_case("session-env", &pwsh, isolated, nothing, nothing, None, true),
        ),
        (
            "session-focus",
            session_case("session-focus", &pwsh, vec![], nothing, focus, None, true),
        ),
        (
            "session-resize-during",
            session_case("session-resize-during", &pwsh, vec![], resize, nothing, None, true),
        ),
        (
            "session-resize-after",
            session_case("session-resize-after", &pwsh, vec![], nothing, resize, None, true),
        ),
        (
            "session-appenv",
            session_case(
                "session-appenv",
                &full,
                appenv,
                nothing,
                nothing,
                Some(tmp.join("home")),
                true,
            ),
        ),
        (
            // 사용자·모든 사용자 프로필을 읽는다(-NoProfile 없음): 러너 이미지의 프로필이 대화형 pwsh를 깨뜨리는지 본다
            "session-profile",
            session_case("session-profile", &pwsh, vec![], nothing, nothing, None, false),
        ),
        (
            "session-tiny-during",
            session_case("session-tiny-during", &pwsh, vec![], tiny, nothing, None, true),
        ),
    ];
    eprintln!("== 요약 ==");
    for (n, ok) in &results {
        eprintln!("{n}: {}", if *ok { "통과(42가 나옴)" } else { "실패" });
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(results.iter().all(|(_, ok)| *ok), "요약: {results:?}");
}
