//! 세 번 누르기·세 번 누른 채 끌기가 줄을 앞뒤 공백까지 통째로 고르는지(#1124).
//! 기준: Ghostty main PR #15488(`SelectionGesture.zig`): `selectLine(.{ .pin = p.pin, .whitespace = null })`,
//! 시험 `SelectionGesture triple-click keeps indentation`(끝 칸 9가 19로 바뀜). PTY는 `/bin/sh`의 `sleep`만 쓴다.
#![cfg(unix)] // PTY에 /bin/sh를 띄우는 시험이라 윈도우에서는 컴파일하지 않는다(#1145)

use std::sync::Arc;

use bt_core::Theme;
use bt_term::{GridSize, SelectKind, Session, SessionEvent, SpawnOptions};

fn mk(cols: u16, rows: u16, input: &str) -> Session {
    let opts = SpawnOptions {
        program: Some("/bin/sh".into()),
        args: vec!["-c".into(), "sleep 120".into()],
        cwd: Some(std::env::temp_dir()),
        scrollback: 1000,
        word_chars: Some(bt_core::config::DEFAULT_WORD_CHARS.to_string()),
        ..Default::default()
    };
    let sink = Arc::new(|_e: SessionEvent| {});
    let s = Session::spawn(opts, GridSize::new(cols, rows), Theme::default(), sink).expect("spawn");
    s.feed_local(input.replace('\n', "\r\n").as_bytes());
    s
}

type Sp = ((usize, usize), (usize, usize));

fn span(s: &Session, cols: usize, rows: usize) -> Option<Sp> {
    let mut first = None;
    let mut last = None;
    for r in 0..rows {
        for c in 0..cols {
            if s.selection_contains(c, r) {
                if first.is_none() {
                    first = Some((c, r));
                }
                last = Some((c, r));
            }
        }
    }
    first.zip(last)
}

/// 세 번 눌러 `click`에서 시작해 `drag`까지 끈다
fn triple(
    s: &Session,
    cols: usize,
    rows: usize,
    click: (usize, usize),
    drag: (usize, usize),
) -> (Option<Sp>, Option<String>) {
    s.select_start(click.0, click.1, SelectKind::Line);
    s.select_update(drag.0, drag.1);
    (span(s, cols, rows), s.selection_text())
}

#[test]
fn triple_click_keeps_indentation_and_full_width() {
    let s = mk(20, 5, "    let x = 1;\n        y();");
    let (sp, text) = triple(&s, 20, 5, (6, 0), (6, 0));
    assert_eq!(sp, Some(((0, 0), (19, 0))));
    assert_eq!(text.as_deref(), Some("    let x = 1;"));
}

#[test]
fn triple_click_drag_keeps_indentation_of_both_lines() {
    let s = mk(20, 5, "    let x = 1;\n        y();");
    let (sp, text) = triple(&s, 20, 5, (6, 0), (2, 1));
    assert_eq!(sp, Some(((0, 0), (19, 1))));
    assert_eq!(text.as_deref(), Some("    let x = 1;\n        y();"));
    // 거꾸로 끌어도 같다
    let (sp, text) = triple(&s, 20, 5, (2, 1), (6, 0));
    assert_eq!(sp, Some(((0, 0), (19, 1))));
    assert_eq!(text.as_deref(), Some("    let x = 1;\n        y();"));
}

#[test]
fn triple_click_on_blank_line_selects_whole_row() {
    let s = mk(20, 5, "ab\n\n  cd");
    let (sp, _) = triple(&s, 20, 5, (3, 1), (3, 1));
    assert_eq!(sp, Some(((0, 1), (19, 1))));
}

#[test]
fn triple_click_drag_over_blank_line_selects_it() {
    let s = mk(20, 5, "ab\n\n  cd");
    let (sp, text) = triple(&s, 20, 5, (1, 0), (5, 1));
    assert_eq!(sp, Some(((0, 0), (19, 1))));
    assert_eq!(text.as_deref(), Some("ab"));
    let (sp, text) = triple(&s, 20, 5, (1, 0), (5, 2));
    assert_eq!(sp, Some(((0, 0), (19, 2))));
    assert_eq!(text.as_deref(), Some("ab\n\n  cd"));
}

#[test]
fn triple_click_soft_wrapped_line_selects_all_rows_whole() {
    // 5칸 폭: "  abc" / "defg " 두 줄이 이어진 한 줄
    let s = mk(5, 5, "  abcdefg");
    let (sp, text) = triple(&s, 5, 5, (2, 1), (2, 1));
    assert_eq!(sp, Some(((0, 0), (4, 1))));
    assert_eq!(text.as_deref(), Some("  abcdefg"));
    let (sp, _) = triple(&s, 5, 5, (3, 0), (3, 0));
    assert_eq!(sp, Some(((0, 0), (4, 1))));
}
