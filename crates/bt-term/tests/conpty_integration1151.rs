//! 윈도우 ConPTY 위의 대화형 pwsh에 깨비 셸 통합 스크립트(`kkaebi.ps1`)를 앱과 똑같은 명령줄로 싣고 입력이 먹는지 본다(#1151).
//! 명령줄: `-NoLogo -NoExit -Command ". ([scriptblock]::Create(...))"`, 폴더는 환경 변수 BT_SHELL_INTEGRATION_DIR로 간다.
//! 감싼 `PSConsoleHostReadLine`이 PSReadLine에 인자 두 개로 불러 예외가 나던 결함(troubleshooting 170)을 막는다.
//! `session-integration`(진짜 스크립트)만 통과·실패를 가른다. 실패했을 때만 원인을 좁히는 참고 경우를 더 돈다:
//! 기능 하나씩, 기능 없음, 감싸기 호출을 지운 사본, 예외를 파일에 남기는 사본. 사본은 임시 폴더에 쓰고 저장소의 스크립트는 건드리지 않는다.
//! pwsh가 없으면 건너뛰지만 BT_REQUIRE_PWSH가 있으면 실패다.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use bt_core::Theme;
use bt_term::{GridSize, Session, SessionEvent, SpawnOptions};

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

const SCRIPT_REL: &str = "powershell/kkaebi.ps1";

/// 앱이 싣는 명령줄(shellint.rs의 `powershell_args`와 같아야 한다)
fn app_args() -> Vec<String> {
    vec![
        "-NoLogo".into(),
        "-NoExit".into(),
        "-Command".into(),
        format!(
            ". ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:BT_SHELL_INTEGRATION_DIR '{SCRIPT_REL}'))))"
        ),
    ]
}

fn repo_integration_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/shell-integration")
}

/// 폴더 안에 `powershell/kkaebi.ps1` 사본을 쓴다. `edit`가 글을 바꾼다
fn script_copy(root: &Path, name: &str, edit: impl Fn(&str) -> String) -> PathBuf {
    let src = std::fs::read_to_string(repo_integration_dir().join(SCRIPT_REL)).unwrap();
    let dir = root.join(name);
    std::fs::create_dir_all(dir.join("powershell")).unwrap();
    std::fs::write(dir.join(SCRIPT_REL), edit(&src)).unwrap();
    dir
}

/// 앱처럼 통합 폴더·기능 목록을 환경 변수로 주고 띄워 `1+41`이 `42`를 내는지
fn case(label: &str, pwsh: &str, dir: &Path, features: &str) -> bool {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let sink = Arc::new(move |e: SessionEvent| {
        let _ = tx.lock().unwrap().send(e);
    });
    let o = SpawnOptions {
        program: Some(pwsh.into()),
        args: app_args(),
        env: vec![
            ("BT_SHELL_INTEGRATION_DIR".into(), dir.to_string_lossy().into_owned()),
            ("BT_SHELL_FEATURES".into(), features.into()),
        ],
        ..Default::default()
    };
    let session = Session::spawn(o, GridSize::new(80, 24), Theme::default(), sink).unwrap();
    std::thread::sleep(Duration::from_secs(4));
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
        if t.matches("42").count() > before.matches("42").count() {
            ok = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let after_text = session.plain_text(true);
    eprintln!(
        "[{label}] 기능={features:?}, 입력 전에 끝남={exited:?}, 42={ok}, 화면 줄 {}, 입력 전 `PS`가 나온 횟수 {}\n--- 입력 전 화면 ---\n{before}\n--- 입력 뒤 화면 ---\n{after_text}\n---",
        after_text.lines().count(),
        before.matches("PS ").count()
    );
    ok
}

#[test]
fn integration_script_takes_input_over_conpty() {
    let Some(pwsh) = pwsh() else { return };
    let tmp = std::env::temp_dir().join(format!("kk-integ1151-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let real = repo_integration_dir();
    let all = "cursor,title,path";

    // 진짜 스크립트, 앱과 같은 기능 목록: 통과·실패를 가르는 유일한 경우
    let main_ok = case("session-integration", &pwsh, &real, all);
    eprintln!(
        "session-integration: {}",
        if main_ok { "통과(42가 나옴)" } else { "실패" }
    );
    if !main_ok {
        // 실패했을 때만 원인을 좁히는 참고 경우를 돌린다(통과하면 시험 시간을 쓰지 않는다)
        let mut info: Vec<(String, bool)> = Vec::new();
        for f in ["", "cursor", "title", "path"] {
            let label = format!("features-{}", if f.is_empty() { "none" } else { f });
            let ok = case(&label, &pwsh, &real, f);
            info.push((label, ok));
        }
        // 감싸기 호출을 모두 지운 사본: `__Kkaebi-WrapReadLine`만 있는 줄과 prompt 안의 호출
        let nowrap = script_copy(&tmp, "nowrap", |s| {
            s.lines()
                .filter(|l| l.trim() != "__Kkaebi-WrapReadLine")
                .collect::<Vec<_>>()
                .join("\n")
        });
        info.push(("no-wrap".into(), case("no-wrap", &pwsh, &nowrap, all)));
        // 감싼 함수 안에서 예외가 나면 파일에 남기는 사본(진단용: 앱의 스크립트는 예외를 화면에 흘리지 않는다)
        let errfile = tmp.join("readline-error.txt");
        let ef = errfile.to_string_lossy().replace('\'', "''");
        let traced = script_copy(&tmp, "traced", |s| {
            // `$line = [Microsoft.PowerShell.PSConsoleReadLine]::ReadLine(...)` 한 줄을 try/catch로 감싼다(인자는 스크립트 그대로)
            let prefix = "$line = ";
            let call = "[Microsoft.PowerShell.PSConsoleReadLine]::ReadLine(";
            let line = s
                .lines()
                .find(|l| l.trim_start().starts_with(prefix) && l.contains(call))
                .expect("스크립트의 ReadLine 호출 줄이 바뀌었다: 사본 만들기를 고쳐야 한다");
            let expr = line.trim_start().strip_prefix(prefix).unwrap();
            s.replace(
                line,
                &format!(
                    "    try {{ $line = {expr} }} catch {{ [IO.File]::AppendAllText('{ef}', ($_ | Out-String)); throw }}"
                ),
            )
        });
        info.push(("traced".into(), case("traced", &pwsh, &traced, all)));
        match std::fs::read_to_string(&errfile) {
            Ok(t) => eprintln!(
                "[traced] 감싼 ReadLine이 낸 예외(앞 1500자):\n{}",
                t.chars().take(1500).collect::<String>()
            ),
            Err(_) => eprintln!("[traced] 예외 파일 없음(예외가 없거나 호출까지 가지 못함)"),
        }

        eprintln!("== 참고 요약 ==");
        for (n, ok) in &info {
            eprintln!("(참고) {n}: {}", if *ok { "42가 나옴" } else { "실패" });
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(
        main_ok,
        "셸 통합 스크립트를 실은 대화형 pwsh가 입력을 받지 않는다: 위 화면과 참고 경우를 본다"
    );
}
