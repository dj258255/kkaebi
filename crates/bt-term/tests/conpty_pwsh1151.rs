//! 윈도우 ConPTY 위의 대화형 pwsh가 입력을 받는지 본다(#1151). 앱 없이 bt-term만으로 한다.
//!   raw-answers    portable-pty만, ConPTY의 시작 질의(ESC[6n, INHERIT_CURSOR)에 답해야 pwsh가 프롬프트를 낸다
//!   session        bt-term의 Session(깨비가 쓰는 길)이 그 질의에 답하고 입력이 먹는다
//! 결과와 받은 바이트(이스케이프를 보이게)를 eprintln!으로 남긴다(`cargo test -- --nocapture`, CI 로그에서 본다).
//! 셸 통합 스크립트를 싣는 경우는 conpty_integration1151.rs. pwsh가 없으면 건너뛰지만 BT_REQUIRE_PWSH가 있으면 실패다.
//! 사용자 프로필이 결과를 바꾸지 않게 `-NoProfile`만 쓴다.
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

fn session_case(pwsh: &str) -> bool {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let sink = Arc::new(move |e: SessionEvent| {
        let _ = tx.lock().unwrap().send(e);
    });
    let o = SpawnOptions {
        program: Some(pwsh.into()),
        args: vec!["-NoLogo".into(), "-NoProfile".into()],
        ..Default::default()
    };
    let session = Session::spawn(o, GridSize::new(80, 24), Theme::default(), sink).unwrap();
    std::thread::sleep(Duration::from_secs(4));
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
        "[session] 입력 전에 끝남={exited:?}, 42={ok}, 화면 줄 {}\n--- 입력 전 화면 ---\n{before}\n--- 입력 뒤 화면 ---\n{after}\n---",
        after.lines().count()
    );
    ok
}

#[test]
fn interactive_pwsh_takes_input_over_conpty() {
    let Some(pwsh) = pwsh() else { return };
    // 답하지 않으면 ConPTY가 `ESC[6n`에서 멈춰 프롬프트가 나오지 않는다(예상된 일, 통과 여부는 따지지 않는다)
    let plain = raw_case(&pwsh, false);
    eprintln!("raw-plain(답하지 않으면 멈춤이 예상): {plain}");
    let results = [("raw-answers", raw_case(&pwsh, true)), ("session", session_case(&pwsh))];
    eprintln!("== 요약 ==");
    for (n, ok) in &results {
        eprintln!("{n}: {}", if *ok { "통과(42가 나옴)" } else { "실패" });
    }
    assert!(results.iter().all(|(_, ok)| *ok), "요약: {results:?}");
}
