//! 명령이 도는 중의 ED 2는 화면을 스크롤백에 올리지 않고 그냥 지운다(#1123).
//! 기준: Ghostty main PR #15479 `Terminal.eraseDisplay`의 `.complete`는
//! `semantic_prompt.seen`이고 `cursor.semantic_content != .output`일 때만 프롬프트 규칙(스크롤)을 쓴다.
//! 격자는 `Term`을 직접 만들어 읽는다(OSC 133은 `osc133`로 적용)

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;
use bt_term::osc133;

struct Dims(usize, usize);
impl Dimensions for Dims {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

#[derive(Clone, Copy)]
struct Quiet;
impl EventListener for Quiet {}

struct T {
    term: Term<Quiet>,
    parser: Processor,
}

impl T {
    fn new(rows: usize) -> Self {
        T {
            term: Term::new(Config::default(), &Dims(10, rows), Quiet),
            parser: Processor::new(),
        }
    }
    fn feed(&mut self, s: &str) -> &mut Self {
        self.parser.advance(&mut self.term, s.as_bytes());
        self
    }
    fn osc(&mut self, data: &str) -> &mut Self {
        osc133::parse(data)
            .unwrap_or_else(|| panic!("OSC 133;{data}"))
            .apply(&mut self.term);
        self
    }
    fn history(&self) -> usize {
        self.term.grid().history_size()
    }
    fn screen_text(&self) -> String {
        (0..self.term.screen_lines() as i32)
            .map(|r| {
                (0..self.term.columns())
                    .map(|c| self.term.grid()[Line(r)][Column(c)].c)
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_string()
    }
    /// 출력 열 줄, 그 아래 `$ clear`를 친 프롬프트(A, B, 글, C). 명령이 도는 중이다
    fn running_clear(rows: usize) -> Self {
        let mut t = T::new(rows);
        for _ in 0..10 {
            t.feed("x\r\n");
        }
        t.osc("A").feed("$ ").osc("B").feed("clear\r\n").osc("C");
        t
    }
}

/// Ghostty 시험 "eraseDisplay complete while a command runs does not scroll"을 옮긴 것:
/// macOS `clear`가 보내는 `CSI 3 J`, `CSI H`, `CSI 2 J`
#[test]
fn macos_clear_while_command_runs_erases_without_scrolling() {
    let mut t = T::running_clear(15);
    let before = t.history();
    t.feed("\x1b[3J\x1b[H\x1b[2J");
    assert_eq!(
        t.history(),
        0,
        "방금 지운 스크롤백에 화면이 도로 쌓이면 안 된다(전 {before})"
    );
    assert_eq!(t.screen_text(), "");
}

#[test]
fn ed2_while_command_runs_does_not_scroll_even_without_ed3() {
    let mut t = T::running_clear(15);
    t.feed("\x1b[H\x1b[2J");
    assert_eq!(t.history(), 0);
    assert_eq!(t.screen_text(), "");
}

/// 프롬프트(133;A·B 뒤)의 ED 2는 그대로 화면을 스크롤백에 올린다(Ghostty #14668)
#[test]
fn ed2_at_prompt_still_scrolls() {
    let mut t = T::new(15);
    for _ in 0..10 {
        t.feed("x\r\n");
    }
    t.osc("A").feed("$ ");
    t.feed("\x1b[2J");
    assert!(t.history() > 0, "프롬프트의 ED 2는 스크롤백에 올린다");
    assert_eq!(t.screen_text(), "");
    // 입력 중(B 뒤)도 같다
    let mut t = T::new(15);
    for _ in 0..10 {
        t.feed("x\r\n");
    }
    t.osc("A").feed("$ ").osc("B").feed("ls");
    t.feed("\x1b[2J");
    assert!(t.history() > 0);
}

/// 명령이 끝나(133;D) 다음 프롬프트(A)가 오면 다시 프롬프트 규칙이다
#[test]
fn ed2_at_next_prompt_after_command_scrolls_again() {
    let mut t = T::running_clear(15);
    t.feed("out\r\n").osc("D").osc("A").feed("$ ");
    t.feed("\x1b[2J");
    assert!(t.history() > 0);
}
