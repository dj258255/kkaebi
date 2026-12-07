//! 새 판 알약과 알림 창의 모양·자리·눌림 판정(#1082). 그리기는 CPU·GPU 두 길이 같은 함수를 부른다(`ui!()` 그림판).
//! 자리 계산은 순수 함수라 그림 없이 시험한다

use bt_core::update::{DialogAction, InstallMethod, Phase, Release};
use bt_core::{Rgb, Theme};
use bt_render::{Canvas, Fonts, draw_text, text_cells, truncate};

/// 알약 바탕(파랑)과 글(흰색)
const BLUE: Rgb = Rgb {
    r: 0x0a,
    g: 0x84,
    b: 0xff,
};
const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };

/// 알림 창 아래의 작은 회색 글
const SIGN_NOTE: &str = "Apple 서명이 없어 설치 뒤 처음 열 때 '그래도 열기'가 다시 필요할 수 있습니다";

/// 그릴 알림 창의 내용
#[derive(Debug, Clone, PartialEq)]
pub struct DialogView {
    pub title: String,
    pub rows: Vec<String>,
    pub status: Option<String>,
    pub buttons: Vec<(&'static str, DialogAction)>,
    pub link: &'static str,
    pub note: &'static str,
}

/// 이번 프레임에 그릴 것: 알약 글과(열려 있으면) 알림 창
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub pill: String,
    pub dialog: Option<DialogView>,
}

pub fn view(release: &Release, phase: &Phase, method: InstallMethod, dialog_open: bool) -> View {
    let pill = match phase {
        Phase::Installing => format!("설치 중…: {}", release.version),
        Phase::Ready => format!("다시 시작해 적용: {}", release.version),
        Phase::Done => format!("설치함: {}", release.version),
        _ => format!("업데이트 있음: {}", release.version),
    };
    let dialog = dialog_open.then(|| {
        let mut rows = vec![format!("판 {}", release.version)];
        if let Some(size) = release.size {
            rows.push(format!("크기 {}", bt_core::update::format_size(size)));
        }
        if let Some(date) = bt_core::update::format_date(&release.published_at) {
            rows.push(format!("나온 날 {date}"));
        }
        DialogView {
            title: "업데이트 있음".into(),
            rows,
            status: bt_core::update::status_line(phase, method),
            buttons: bt_core::update::buttons(phase, method),
            link: "릴리스 노트 보기 ↗",
            note: SIGN_NOTE,
        }
    });
    View { pill, dialog }
}

/// 사각형(왼쪽 위, 크기)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl R {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x as f64
            && py >= self.y as f64
            && px < (self.x + self.w as i32) as f64
            && py < (self.y + self.h as i32) as f64
    }
}

/// 글꼴 셀(폭, 높이)
#[derive(Debug, Clone, Copy)]
pub struct Cell {
    pub w: u32,
    pub h: u32,
}

/// 보안 키보드 입력 자물쇠(`tabbar::draw_secure_badge`)가 오른쪽에서 차지하는 폭: 알약이 그 왼쪽으로 비켜 선다
pub fn secure_badge_extent(cell: Cell) -> u32 {
    cell.h + cell.h / 2 + (cell.h / 2).max(4)
}

/// 알약 자리: 맨 위(`top`)에서 안쪽 여백만큼 내려, 오른쪽 끝(`right` 안쪽)에 붙인다. 창이 좁으면 글을 줄인다
pub fn pill_rect(canvas_w: u32, cell: Cell, top: u32, right: u32, text: &str) -> (R, String) {
    let margin = (cell.h / 2).max(4) as i32;
    let room = ((canvas_w / cell.w.max(1)) as usize).saturating_sub(4).max(6);
    let text = truncate(text, room.min(40));
    let w = cell.w * (text_cells(&text) as u32 + 2);
    let h = cell.h + cell.h / 2;
    let x = (canvas_w as i32 - right as i32 - w as i32 - margin).max(0);
    (
        R {
            x,
            y: top as i32 + margin,
            w,
            h,
        },
        text,
    )
}

/// 알림 창의 자리
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogLayout {
    pub frame: R,
    pub title: (i32, i32),
    pub rows: Vec<(i32, i32, String)>,
    pub status: Vec<(i32, i32, String)>,
    pub buttons: Vec<R>,
    pub link: R,
    pub note: Vec<(i32, i32, String)>,
}

/// `max_cells` 칸 안에서 줄을 바꾼다. 공백에서 바꾸고(바꾼 자리의 공백은 버림), 한 줄보다 긴 낱말만
/// 글자 단위로 자른다. 한글 문장도 띄어쓰기로 낱말을 나누므로 "열 / 기"처럼 끊지 않는다
pub fn wrap_cells(s: &str, max_cells: usize) -> Vec<String> {
    let max_cells = max_cells.max(2);
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut used = 0;
    for word in s.split(' ').filter(|w| !w.is_empty()) {
        let ww = text_cells(word);
        if used > 0 && used + 1 + ww <= max_cells {
            cur.push(' ');
            cur.push_str(word);
            used += 1 + ww;
            continue;
        }
        if used > 0 {
            lines.push(std::mem::take(&mut cur));
            used = 0;
        }
        // 새 줄의 첫 낱말: 넘치면 글자 단위로 자른다
        for c in word.chars() {
            let w = bt_render::text::char_cells(c);
            if used + w > max_cells {
                lines.push(std::mem::take(&mut cur));
                used = 0;
            }
            cur.push(c);
            used += w;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// 알림 창 자리: 창 가운데, 폭은 내용에 맞추되 창 안에 든다
pub fn dialog_layout(canvas_w: u32, canvas_h: u32, cell: Cell, v: &DialogView) -> DialogLayout {
    let cw = cell.w.max(1) as i32;
    let line_h = (cell.h + cell.h / 3) as i32;
    let avail = ((canvas_w / cell.w.max(1)) as usize).saturating_sub(4).max(12);
    // 단추 안쪽 여백과 단추 사이: 넉넉하게(4, 2), 창이 좁아 안 들어가면 빠듯하게(2, 1)
    let spread = |pad: usize, gap: usize| {
        let cells: Vec<usize> = v.buttons.iter().map(|b| text_cells(b.0) + pad).collect();
        let total = cells.iter().sum::<usize>() + gap * cells.len().saturating_sub(1);
        (cells, total, gap)
    };
    let (btn_cells, btn_total, gap) = match spread(4, 2) {
        wide if wide.1 <= avail.saturating_sub(4) => wide,
        _ => spread(2, 1),
    };
    let content = [
        text_cells(&v.title),
        v.rows.iter().map(|r| text_cells(r)).max().unwrap_or(0),
        btn_total,
        text_cells(v.link),
        44,
    ]
    .into_iter()
    .max()
    .unwrap_or(44);
    let inner = content.min(avail.saturating_sub(4));
    let cells = (inner + 4).min(avail);
    let w = cells as u32 * cell.w;
    let inner_cells = cells - 4;
    let x = (canvas_w as i32 - w as i32) / 2;
    let pad = line_h / 2;
    let tx = x + 2 * cw;
    let mut y = pad;
    let title = (tx, y);
    y += line_h + line_h / 2;
    let mut rows = Vec::new();
    for r in &v.rows {
        rows.push((tx, y, truncate(r, inner_cells)));
        y += line_h;
    }
    let mut status = Vec::new();
    if let Some(s) = &v.status {
        y += line_h / 4;
        for l in wrap_cells(s, inner_cells) {
            status.push((tx, y, l));
            y += line_h;
        }
    }
    y += line_h / 2;
    // 단추: 오른쪽 끝에서 왼쪽으로
    let btn_h = cell.h + cell.h / 2;
    let mut buttons = vec![
        R {
            x: 0,
            y,
            w: 0,
            h: btn_h
        };
        v.buttons.len()
    ];
    let mut bx = x + w as i32 - 2 * cw;
    for i in (0..v.buttons.len()).rev() {
        let bw = btn_cells[i] as u32 * cell.w;
        bx -= bw as i32;
        buttons[i] = R {
            x: bx,
            y,
            w: bw,
            h: btn_h,
        };
        bx -= gap as i32 * cw;
    }
    y += btn_h as i32 + line_h / 2;
    let link_w = (text_cells(v.link) as u32).min(inner_cells as u32) * cell.w;
    let link = R {
        x: tx,
        y,
        w: link_w,
        h: line_h as u32,
    };
    y += line_h + line_h / 4;
    let mut note = Vec::new();
    for l in wrap_cells(v.note, inner_cells) {
        note.push((tx, y, l));
        y += line_h;
    }
    y += pad;
    let h = y as u32;
    // 위에서 한 줄 아래에 둔다(확인 막대와 같은 높이 감각). 창이 낮으면 맨 위로
    let top = (cell.h as i32).min((canvas_h as i32 - h as i32).max(0));
    let shift = |py: i32| py + top;
    DialogLayout {
        frame: R { x, y: top, w, h },
        title: (title.0, shift(title.1)),
        rows: rows.into_iter().map(|(a, b, c)| (a, shift(b), c)).collect(),
        status: status.into_iter().map(|(a, b, c)| (a, shift(b), c)).collect(),
        buttons: buttons.into_iter().map(|r| R { y: shift(r.y), ..r }).collect(),
        link: R {
            y: shift(link.y),
            ..link
        },
        note: note.into_iter().map(|(a, b, c)| (a, shift(b), c)).collect(),
    }
}

/// 눌린 곳
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Pill,
    Button(usize),
    Link,
    /// 알림 창 안의 빈 곳(아무 일도 하지 않는다)
    Inside,
    /// 알림 창 밖(창이 열려 있으면 아무 일도 하지 않고 삼킨다)
    Outside,
}

/// 마우스 `(x, y)`가 어디인가. `win`은 창 크기, `place`는 알약의 (맨 위, 오른쪽 안쪽 띠).
/// 알림 창이 열려 있으면 알약은 보지 않는다(창이 우선)
pub fn hit(win: (u32, u32), cell: Cell, place: (u32, u32), v: &View, mouse: (f64, f64)) -> Hit {
    let ((canvas_w, canvas_h), (top, right), (px, py)) = (win, place, mouse);
    if let Some(d) = &v.dialog {
        let l = dialog_layout(canvas_w, canvas_h, cell, d);
        if let Some(i) = l.buttons.iter().position(|b| b.contains(px, py)) {
            return Hit::Button(i);
        }
        if l.link.contains(px, py) {
            return Hit::Link;
        }
        return if l.frame.contains(px, py) {
            Hit::Inside
        } else {
            Hit::Outside
        };
    }
    if pill_rect(canvas_w, cell, top, right, &v.pill).0.contains(px, py) {
        Hit::Pill
    } else {
        Hit::Outside
    }
}

/// 둥근 알약(양끝 반원, 계단 모양)
fn fill_pill(canvas: &mut Canvas, r: R, color: Rgb) {
    let rad = r.h as f64 / 2.0;
    for dy in 0..r.h {
        let off = (dy as f64 + 0.5 - rad).abs();
        let inset = if off < rad {
            (rad - (rad * rad - off * off).sqrt()).round() as u32
        } else {
            r.h / 2
        };
        let w = r.w.saturating_sub(inset * 2);
        canvas.fill_rect(r.x + inset as i32, r.y + dy as i32, w, 1, color);
    }
}

/// 창 오른쪽 위의 알약
pub fn draw_pill(canvas: &mut Canvas, fonts: &mut Fonts, top: u32, right: u32, text: &str) {
    let m = fonts.metrics();
    let (r, text) = pill_rect(
        canvas.width,
        Cell {
            w: m.width,
            h: m.height,
        },
        top,
        right,
        text,
    );
    fill_pill(canvas, r, BLUE);
    draw_text(
        canvas,
        fonts,
        r.x + m.width as i32,
        r.y + (r.h as i32 - m.height as i32) / 2,
        &text,
        WHITE,
        true,
    );
}

/// 알림 창
pub fn draw_dialog(canvas: &mut Canvas, fonts: &mut Fonts, theme: &Theme, v: &DialogView) {
    let m = fonts.metrics();
    let l = dialog_layout(
        canvas.width,
        canvas.height,
        Cell {
            w: m.width,
            h: m.height,
        },
        v,
    );
    let f = l.frame;
    canvas.fill_rect(f.x, f.y, f.w, f.h, theme.background.mix(theme.foreground, 0.08));
    canvas.stroke_rect(f.x, f.y, f.w, f.h, m.stroke.max(1), BLUE);
    let dim = theme.foreground.mix(theme.background, 0.4);
    draw_text(canvas, fonts, l.title.0, l.title.1, &v.title, theme.foreground, true);
    for (x, y, s) in &l.rows {
        draw_text(canvas, fonts, *x, *y, s, theme.foreground, false);
    }
    for (x, y, s) in &l.status {
        draw_text(canvas, fonts, *x, *y, s, theme.palette[3], false);
    }
    let last = v.buttons.len().saturating_sub(1);
    for (i, (b, (label, _))) in l.buttons.iter().zip(&v.buttons).enumerate() {
        let main = i == last;
        if main {
            canvas.fill_rect(b.x, b.y, b.w, b.h, BLUE);
        } else {
            canvas.fill_rect(b.x, b.y, b.w, b.h, theme.background.mix(theme.foreground, 0.18));
        }
        let color = if main { WHITE } else { theme.foreground };
        let tw = text_cells(label) as i32 * m.width as i32;
        draw_text(
            canvas,
            fonts,
            b.x + (b.w as i32 - tw) / 2,
            b.y + (b.h as i32 - m.height as i32) / 2,
            label,
            color,
            main,
        );
    }
    draw_text(
        canvas,
        fonts,
        l.link.x,
        l.link.y,
        v.link,
        BLUE.mix(theme.foreground, 0.25),
        false,
    );
    for (x, y, s) in &l.note {
        draw_text(canvas, fonts, *x, *y, s, dim, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: Cell = Cell { w: 10, h: 20 };

    fn release() -> Release {
        Release {
            version: "0.128.0".into(),
            published_at: "2026-12-05T10:11:12Z".into(),
            html_url: "https://github.com/dj258255/kkaebi/releases/tag/v0.128.0".into(),
            size: Some(9_900_000),
        }
    }

    #[test]
    fn 알약_글과_알림_창_내용() {
        let v = view(&release(), &Phase::Offer, InstallMethod::Cask, false);
        assert_eq!(v.pill, "업데이트 있음: 0.128.0");
        assert!(v.dialog.is_none());
        let d = view(&release(), &Phase::Offer, InstallMethod::Cask, true)
            .dialog
            .unwrap();
        assert_eq!(d.title, "업데이트 있음");
        assert_eq!(d.rows, ["판 0.128.0", "크기 9.9MB", "나온 날 2026년 12월 5일"]);
        assert_eq!(d.link, "릴리스 노트 보기 ↗");
        assert!(d.note.contains("그래도 열기"));
        // 자산이 없으면 크기 줄을 뺀다
        let mut r = release();
        r.size = None;
        let d = view(&r, &Phase::Offer, InstallMethod::Cask, true).dialog.unwrap();
        assert_eq!(d.rows, ["판 0.128.0", "나온 날 2026년 12월 5일"]);
        assert_eq!(
            view(&r, &Phase::Ready, InstallMethod::Cask, false).pill,
            "다시 시작해 적용: 0.128.0"
        );
    }

    #[test]
    fn 알약은_오른쪽_위에_붙고_창_안에_든다() {
        let (r, text) = pill_rect(800, CELL, 30, 0, "업데이트 있음: 0.128.0");
        assert_eq!(text, "업데이트 있음: 0.128.0");
        assert_eq!(r.y, 30 + 10, "맨 위에서 안쪽 여백만큼 아래");
        assert_eq!(r.x + r.w as i32 + 10, 800, "오른쪽 끝에서 여백만큼 안쪽");
        // 오른쪽 세로 탭 띠가 있으면 그만큼 왼쪽으로
        let (r2, _) = pill_rect(800, CELL, 30, 120, &text);
        assert_eq!(r2.x, r.x - 120);
        // 아주 좁은 창: 글을 줄이고 왼쪽 밖으로 나가지 않는다
        let (r3, t3) = pill_rect(120, CELL, 0, 0, "업데이트 있음: 0.128.0");
        assert!(r3.x >= 0 && r3.x + r3.w as i32 <= 120, "{r3:?}");
        assert!(t3.ends_with('…'), "{t3}");
    }

    #[test]
    fn 알림_창은_창_안에_들고_단추는_오른쪽에서_왼쪽으로_겹치지_않는다() {
        let d = view(&release(), &Phase::Offer, InstallMethod::Cask, true)
            .dialog
            .unwrap();
        for w in [1000u32, 700, 520] {
            let l = dialog_layout(w, 800, CELL, &d);
            assert!(
                l.frame.x >= 0 && l.frame.x + l.frame.w as i32 <= w as i32,
                "{w}: {:?}",
                l.frame
            );
            assert!(l.frame.y + l.frame.h as i32 <= 800);
            assert_eq!(l.buttons.len(), 3);
            for b in &l.buttons {
                assert!(
                    b.x >= l.frame.x && b.x + b.w as i32 <= l.frame.x + l.frame.w as i32,
                    "{w}: {b:?}"
                );
            }
            for pair in l.buttons.windows(2) {
                assert!(pair[0].x + pair[0].w as i32 <= pair[1].x, "{w}: 단추가 겹친다");
            }
            // 모든 글줄이 틀 안에 든다
            for (x, y, s) in l.rows.iter().chain(&l.status).chain(&l.note) {
                let right = *x + CELL.w as i32 * text_cells(s) as i32;
                assert!(
                    right <= l.frame.x + l.frame.w as i32 && *y + CELL.h as i32 <= l.frame.y + l.frame.h as i32,
                    "{w}: {s}"
                );
            }
        }
    }

    #[test]
    fn 눌린_곳을_가른다() {
        let v = view(&release(), &Phase::Offer, InstallMethod::Cask, false);
        let (pill, _) = pill_rect(800, CELL, 30, 0, &v.pill);
        let (cx, cy) = (pill.x as f64 + 3.0, pill.y as f64 + 3.0);
        assert_eq!(hit((800, 600), CELL, (30, 0), &v, (cx, cy)), Hit::Pill);
        assert_eq!(hit((800, 600), CELL, (30, 0), &v, (5.0, 500.0)), Hit::Outside);
        let open = view(&release(), &Phase::Offer, InstallMethod::Cask, true);
        let l = dialog_layout(800, 600, CELL, open.dialog.as_ref().unwrap());
        for (i, b) in l.buttons.iter().enumerate() {
            assert_eq!(
                hit((800, 600), CELL, (30, 0), &open, (b.x as f64 + 1.0, b.y as f64 + 1.0)),
                Hit::Button(i)
            );
        }
        assert_eq!(
            hit(
                (800, 600),
                CELL,
                (30, 0),
                &open,
                (l.link.x as f64 + 1.0, l.link.y as f64 + 1.0)
            ),
            Hit::Link
        );
        assert_eq!(
            hit(
                (800, 600),
                CELL,
                (30, 0),
                &open,
                (l.frame.x as f64 + 1.0, l.frame.y as f64 + 1.0)
            ),
            Hit::Inside
        );
        // 알림 창이 열려 있으면 알약 자리를 눌러도 알약이 아니다(창 안이면 빈 곳)
        assert_ne!(hit((800, 600), CELL, (30, 0), &open, (cx, cy)), Hit::Pill);
        assert_eq!(hit((800, 600), CELL, (30, 0), &open, (1.0, 599.0)), Hit::Outside);
    }

    #[test]
    fn 줄바꿈은_칸_수를_넘지_않는다() {
        for max in [10, 25, 47] {
            for l in wrap_cells(SIGN_NOTE, max) {
                assert!(text_cells(&l) <= max, "{l}");
            }
        }
        assert_eq!(wrap_cells("", 10), Vec::<String>::new());
        assert_eq!(wrap_cells("abc", 10), ["abc"]);
        // 줄을 바꾼 자리의 공백 하나만 빠지고 글은 그대로다
        assert_eq!(wrap_cells(SIGN_NOTE, 30).join(" "), SIGN_NOTE);
    }

    #[test]
    fn 줄바꿈은_낱말_가운데서_끊지_않고_줄을_공백으로_시작하지_않는다() {
        // 실제 창에서 "'그래도 열 / 기'가", 다음 판에서 " 열기'가"로 끊겼던 폭들
        for max in 20..=60 {
            for l in wrap_cells(SIGN_NOTE, max) {
                assert!(!l.starts_with(' ') && !l.ends_with(' '), "{max}칸: {l:?}");
                for w in l.split(' ') {
                    assert!(SIGN_NOTE.split(' ').any(|x| x == w), "{max}칸: 낱말이 잘림 {w:?}");
                }
            }
        }
        // 칸보다 긴 낱말만 글자 단위로 자른다
        assert_eq!(wrap_cells("가나다라마바 사", 6), ["가나다", "라마바", "사"]);
    }
}
