//! 윈도우: 자식이 끝나면 의사 콘솔(ConPTY)을 닫지 않아도 `Exited`가 온다(#1151).
//! ConPTY는 자식이 끝나도 의사 콘솔을 닫기 전에는 읽기 쪽에 EOF를 주지 않아, 읽기가 끝나기를 기다리던 전의 방식은
//! 셸이 `exit`해도 탭이 닫히지 않았다. 사용자 프로필이 결과를 바꾸지 않게 `cmd.exe /c`만 쓴다.
#![cfg(windows)]

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use bt_core::Theme;
use bt_term::{GridSize, Session, SessionEvent, SpawnOptions};

fn run(args: &[&str]) -> (Session, mpsc::Receiver<SessionEvent>) {
    let (tx, rx) = mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    let sink = Arc::new(move |e: SessionEvent| {
        let _ = tx.lock().unwrap().send(e);
    });
    let o = SpawnOptions {
        program: Some("cmd.exe".into()),
        args: args.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    };
    (
        Session::spawn(o, GridSize::new(80, 24), Theme::default(), sink).unwrap(),
        rx,
    )
}

/// `Exited`의 종료 코드. 기한 안에 안 오면 `None`
fn exit_code(rx: &mpsc::Receiver<SessionEvent>, limit: Duration) -> Option<Option<u32>> {
    let start = Instant::now();
    while let Some(left) = limit.checked_sub(start.elapsed()) {
        match rx.recv_timeout(left) {
            Ok(SessionEvent::Exited(c)) => return Some(c),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

#[test]
fn exited_arrives_with_the_exit_code_without_closing_the_pseudo_console() {
    let (_session, rx) = run(&["/c", "exit 3"]);
    assert_eq!(
        exit_code(&rx, Duration::from_secs(15)),
        Some(Some(3)),
        "자식이 끝났는데 15초 안에 Exited가 오지 않았다(ConPTY가 EOF를 주지 않음)"
    );
}

#[test]
fn output_written_just_before_exit_is_not_cut_off() {
    let (session, rx) = run(&["/c", "echo KK-LAST-LINE"]);
    assert_eq!(exit_code(&rx, Duration::from_secs(15)), Some(Some(0)));
    let screen = session.plain_text(false);
    assert!(screen.contains("KK-LAST-LINE"), "끝나기 직전 출력이 잘렸다: {screen:?}");
}
