//! 설정 창이 그리는 항목 목록(#1080). `kkaebi +settings-schema`가 JSON으로 내보낸다.
//! 어떤 키를 어떤 모양으로 보일지는 여기에만 있고, 값을 받을지는 설정 해석기(`config_edit::check_value`)가 정한다

use std::path::Path;

use serde_json::{Value, json};

use crate::theme::{Rgb, Theme, parse_palette_entry};

/// 항목의 입력 모양
pub enum Kind {
    Bool,
    Number {
        min: f64,
        max: f64,
        step: f64,
    },
    /// `(값, 한국어 이름)`
    Enum(&'static [(&'static str, &'static str)]),
    Color,
    /// 한 줄 글(경로·명령·`10%` 같은 꼴). 입력을 마치면 저장하고 비우면 기본값으로 돌린다(#1142)
    Text,
    /// 설치된 고정폭 글꼴(밖에서 채운다)
    Font,
    /// 한글을 가진 설치된 글꼴(밖에서 채운다). 고정폭·비례폭 모두. 값은 한글 범위 `font-codepoint-map` 한 줄이 들고 있다(#1113)
    HangulFont,
    /// 테마 이름(밖에서 채운다)
    Theme,
}

pub struct Item {
    pub key: &'static str,
    pub title: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    pub default: &'static str,
}

pub struct Group {
    pub id: &'static str,
    pub title: &'static str,
    /// SF Symbols 이름
    pub symbol: &'static str,
    pub items: &'static [Item],
}

const fn num(min: f64, max: f64, step: f64) -> Kind {
    Kind::Number { min, max, step }
}

/// 설정 창의 탭과 항목. 깨비가 실제로 아는 키만 둔다(시험이 지킨다)
pub const GROUPS: &[Group] = &[
    Group {
        id: "font",
        title: "글꼴",
        symbol: "textformat",
        items: &[
            Item {
                key: "font-family",
                title: "글꼴",
                help: "터미널 글자에 쓸 고정폭 글꼴입니다. 비우면 넣어 둔 JetBrains Mono를 씁니다. 이 글꼴에 없는 한글은 Pretendard(깔려 있으면) 또는 Apple SD Gothic Neo로 그립니다. 한글은 아래 '한글 글꼴'에서 따로 고릅니다",
                kind: Kind::Font,
                default: "",
            },
            Item {
                key: "font-codepoint-map",
                title: "한글 글꼴",
                help: "한글(자모·음절)을 그릴 글꼴입니다. 자동이면 Pretendard가 깔려 있을 때 Pretendard, 없으면 Apple SD Gothic Neo입니다. 고정폭이 아닌 글꼴도 고를 수 있고, 한글은 두 칸에 맞춰 그립니다",
                kind: Kind::HangulFont,
                default: "",
            },
            Item {
                key: "font-size",
                title: "글꼴 크기",
                help: "새 창의 처음 글자 크기(포인트)입니다",
                kind: num(6.0, 72.0, 0.5),
                default: "13",
            },
            Item {
                key: "font-thicken",
                title: "글자 두껍게",
                help: "글자의 윤곽을 부풀려 조금 더 굵게 그립니다",
                kind: Kind::Bool,
                default: "false",
            },
            Item {
                key: "adjust-cell-height",
                title: "줄 간격",
                help: "칸 높이에 더하거나 뺍니다. 점(2, -1)이나 퍼센트(10%)로 적고, 비우면 그대로입니다",
                kind: Kind::Text,
                default: "",
            },
            Item {
                key: "adjust-cell-width",
                title: "글자 간격",
                help: "칸 너비에 더하거나 뺍니다. 점(1, -1)이나 퍼센트(5%)로 적고, 비우면 그대로입니다",
                kind: Kind::Text,
                default: "",
            },
        ],
    },
    Group {
        id: "appearance",
        title: "모양",
        symbol: "paintpalette",
        items: &[
            // 테마 카드 목록이 길어 그 뒤에 두면 화면 밖이다. 자주 찾는 투명도를 맨 앞에 둔다(#1170)
            Item {
                key: "background-opacity",
                title: "배경 불투명도",
                help: "1이면 불투명, 낮추면 창 뒤가 비칩니다",
                kind: num(0.0, 1.0, 0.05),
                default: "1",
            },
            Item {
                key: "background-blur",
                title: "배경 흐림",
                help: "배경이 투명할 때 창 뒤를 흐립니다(macOS). 유리 값은 macOS 26부터입니다",
                kind: Kind::Enum(&[
                    ("false", "끔"),
                    ("true", "켬"),
                    ("macos-glass-regular", "보통 유리"),
                    ("macos-glass-clear", "맑은 유리"),
                ]),
                default: "false",
            },
            Item {
                key: "theme",
                title: "테마",
                help: "색 구성입니다. 비우면 기본 색을 씁니다. 시스템 모양 따라 바꾸기를 켜면 밝을 때와 어두울 때를 따로 고릅니다",
                kind: Kind::Theme,
                default: "",
            },
            Item {
                key: "window-theme",
                title: "창 모양",
                help: "제목 막대·신호등 단추의 밝음·어두움입니다. 자동은 바탕색 밝기를 따르고(밝은·어두운 테마를 짝으로 골랐으면 시스템 모양), 시스템은 시스템 모양을 따릅니다. 밝게·어둡게는 고정입니다. 바꾸면 열려 있는 창에 바로 반영됩니다",
                kind: Kind::Enum(&[
                    ("auto", "자동"),
                    ("system", "시스템 모양 따라"),
                    ("light", "밝게"),
                    ("dark", "어둡게"),
                ]),
                default: "auto",
            },
            Item {
                key: "window-padding-x",
                title: "가로 여백",
                help: "창 안쪽 왼쪽·오른쪽 여백(포인트)입니다",
                kind: num(0.0, 100.0, 1.0),
                default: "10",
            },
            Item {
                key: "window-padding-y",
                title: "세로 여백",
                help: "창 안쪽 위·아래 여백(포인트)입니다",
                kind: num(0.0, 100.0, 1.0),
                default: "8",
            },
            Item {
                key: "unfocused-split-opacity",
                title: "고르지 않은 칸 불투명도",
                help: "화면을 나눴을 때 고르지 않은 칸의 불투명도입니다. 낮을수록 흐립니다",
                kind: num(0.15, 1.0, 0.05),
                default: "0.7",
            },
            Item {
                key: "macos-icon",
                title: "앱 아이콘",
                help: "Dock과 앱 목록의 아이콘입니다. 그림 파일을 쓰는 custom은 설정 파일에 적습니다",
                kind: Kind::Enum(&[
                    ("official", "기본"),
                    ("blueprint", "청사진"),
                    ("chalkboard", "칠판"),
                    ("microchip", "마이크로칩"),
                    ("glass", "유리"),
                    ("holographic", "홀로그램"),
                    ("paper", "종이"),
                    ("retro", "레트로"),
                    ("xray", "엑스레이"),
                ]),
                default: "official",
            },
            Item {
                key: "minimum-contrast",
                title: "최소 명암비",
                help: "글자와 바탕의 명암비가 이보다 낮으면 글자색을 흰색이나 검은색으로 바꿉니다. 1이면 끕니다",
                kind: num(1.0, 21.0, 0.5),
                default: "1",
            },
            Item {
                key: "bold-is-bright",
                title: "굵은 글자를 밝게",
                help: "굵은 글자의 0~7번 색을 밝은 8~15번 색으로 그립니다",
                kind: Kind::Bool,
                default: "false",
            },
            Item {
                key: "window-padding-balance",
                title: "남는 자리 나누기",
                help: "칸 크기로 나누고 남는 자리를 네 변에 나눕니다. 같게는 위 여백을 좌우와 같게 맞춥니다",
                kind: Kind::Enum(&[("true", "켬"), ("equal", "같게"), ("false", "끔(오른쪽·아래로 몰림)")]),
                default: "true",
            },
            Item {
                key: "background-image",
                title: "배경 그림",
                help: "창 바탕에 깔 PNG·JPEG 파일 경로입니다. 비우면 그림이 없습니다",
                kind: Kind::Text,
                default: "",
            },
            Item {
                key: "background-image-opacity",
                title: "배경 그림 불투명도",
                help: "낮추면 그림이 흐려집니다",
                kind: num(0.0, 1.0, 0.05),
                default: "1",
            },
        ],
    },
    Group {
        id: "cursor",
        title: "커서",
        symbol: "cursorarrow.rays",
        items: &[
            Item {
                key: "cursor-style",
                title: "커서 모양",
                help: "프로그램이 바꾸면 그쪽이 이깁니다",
                kind: Kind::Enum(&[
                    ("block", "블록"),
                    ("bar", "막대"),
                    ("underline", "밑줄"),
                    ("block_hollow", "속 빈 블록"),
                ]),
                default: "block",
            },
            Item {
                key: "cursor-style-blink",
                title: "커서 깜빡임",
                help: "비워 두면 프로그램이 정한 대로 따르고, 정하지 않았으면 깜빡이지 않습니다",
                kind: Kind::Enum(&[("", "기본"), ("true", "깜빡임"), ("false", "깜빡이지 않음")]),
                default: "",
            },
            Item {
                key: "cursor-color",
                title: "커서 색",
                help: "비우면 지금 글자색을 따릅니다",
                kind: Kind::Color,
                default: "",
            },
            Item {
                key: "cursor-opacity",
                title: "커서 불투명도",
                help: "1보다 작으면 칸 위에 섞어 그립니다",
                kind: num(0.0, 1.0, 0.05),
                default: "1",
            },
        ],
    },
    Group {
        id: "window",
        title: "창",
        symbol: "macwindow",
        items: &[
            Item {
                key: "window-decoration",
                title: "창 꾸밈",
                help: "없음이면 제목 막대와 테두리가 없는 창을 만듭니다",
                kind: Kind::Enum(&[
                    ("auto", "자동"),
                    ("client", "앱이 그림"),
                    ("server", "시스템이 그림"),
                    ("none", "없음"),
                ]),
                default: "auto",
            },
            Item {
                key: "macos-titlebar-style",
                title: "제목 막대 모양",
                help: "새 창부터 적용합니다. 숨김은 제목 막대와 신호등 단추를 감춥니다",
                kind: Kind::Enum(&[
                    ("native", "기본"),
                    ("transparent", "투명"),
                    ("tabs", "탭"),
                    ("hidden", "숨김"),
                ]),
                default: "transparent",
            },
            Item {
                key: "window-show-tab-bar",
                title: "탭 막대 보이기",
                help: "자동은 탭이 둘 이상일 때만 보입니다. 안 보임이어도 탭은 키·팔레트로 다룹니다",
                kind: Kind::Enum(&[
                    ("auto", "자동(탭이 둘 이상일 때)"),
                    ("always", "항상"),
                    ("never", "안 보임"),
                ]),
                default: "auto",
            },
            Item {
                key: "window-new-tab-position",
                title: "새 탭 자리",
                help: "새 탭을 지금 탭 바로 뒤에 둘지, 맨 끝에 둘지 정합니다",
                kind: Kind::Enum(&[("current", "지금 탭 뒤"), ("end", "맨 끝")]),
                default: "current",
            },
            Item {
                key: "window-close-tab-focus",
                title: "탭을 닫은 뒤",
                help: "보던 탭을 닫으면 어느 쪽 탭으로 옮길지 정합니다. 그쪽에 탭이 없으면 있는 쪽으로 갑니다",
                kind: Kind::Enum(&[("right", "오른쪽 탭으로"), ("left", "왼쪽 탭으로")]),
                default: "right",
            },
            Item {
                key: "window-save-state",
                title: "창 상태 저장",
                help: "앱을 끌 때 창·탭·분할 배치를 적어 두고 다음에 켤 때 되살립니다",
                kind: Kind::Enum(&[("default", "기본"), ("always", "항상"), ("never", "저장하지 않음")]),
                default: "default",
            },
            Item {
                key: "confirm-close-surface",
                title: "닫기 확인",
                help: "프로그램이 도는 칸·탭·창을 닫을 때 먼저 묻습니다. 항상은 셸이 살아 있으면 늘 묻습니다",
                kind: Kind::Enum(&[
                    ("true", "실행 중일 때 묻기"),
                    ("false", "묻지 않기"),
                    ("always", "항상 묻기"),
                ]),
                default: "true",
            },
            Item {
                key: "quit-after-last-window-closed",
                title: "마지막 창을 닫으면 종료",
                help: "끄면 마지막 창을 닫아도 앱이 남고, 메뉴로 새 창을 엽니다",
                kind: Kind::Bool,
                default: if cfg!(target_os = "macos") { "false" } else { "true" },
            },
            Item {
                key: "window-width",
                title: "처음 창 너비(칸)",
                help: "새 창부터 적용합니다. 10 이상의 칸 수이고, 높이와 함께 적어야 합니다. 비우면 기본 크기입니다",
                kind: Kind::Text,
                default: "",
            },
            Item {
                key: "window-height",
                title: "처음 창 높이(줄)",
                help: "새 창부터 적용합니다. 4 이상의 줄 수이고, 너비와 함께 적어야 합니다. 비우면 기본 크기입니다",
                kind: Kind::Text,
                default: "",
            },
        ],
    },
    Group {
        id: "shell",
        title: "셸",
        symbol: "terminal",
        items: &[
            Item {
                key: "command",
                title: "실행 명령",
                help: "새 탭부터 로그인 셸 대신 이 명령을 띄웁니다. 비우면 로그인 셸입니다",
                kind: Kind::Text,
                default: "",
            },
            Item {
                key: "working-directory",
                title: "시작 폴더",
                help: "새 탭부터 적용합니다. home, inherit(지금 칸의 폴더를 이어받음) 또는 경로를 적습니다",
                kind: Kind::Text,
                default: "inherit",
            },
            Item {
                key: "shell-integration",
                title: "셸 통합",
                help: "새 탭부터 적용합니다. detect는 셸을 알아보고 통합을 싣습니다. 없음이면 싣지 않습니다",
                kind: Kind::Enum(&[
                    ("detect", "자동"),
                    ("none", "없음"),
                    ("zsh", "zsh"),
                    ("bash", "bash"),
                    ("fish", "fish"),
                    ("nushell", "nushell"),
                    ("elvish", "elvish"),
                    ("powershell", "PowerShell"),
                ]),
                default: "detect",
            },
            Item {
                key: "scrollback-limit-bytes",
                title: "스크롤백 용량",
                help: "새 탭부터 적용합니다. 지난 출력을 쥐는 바이트 수이고, 1000바이트를 한 줄로 쳐서 줄 수를 정합니다",
                kind: num(1000000.0, 500000000.0, 1000000.0),
                default: "10000000",
            },
        ],
    },
    Group {
        id: "input",
        title: "입력",
        symbol: "keyboard",
        items: &[
            Item {
                key: "macos-option-as-alt",
                title: "Option 키를 Alt로",
                help: "Option이 만든 글자 대신 Alt 글자(ESC 앞붙이기)를 보냅니다",
                kind: Kind::Enum(&[
                    ("false", "쓰지 않음"),
                    ("true", "양쪽"),
                    ("left", "왼쪽만"),
                    ("right", "오른쪽만"),
                ]),
                default: "false",
            },
            Item {
                key: "copy-on-select",
                title: "고르면 복사",
                help: "글을 고르는 것을 마치면 자동으로 복사합니다. 선택 클립보드는 시스템 클립보드와 따로입니다",
                kind: Kind::Enum(&[
                    ("none", "복사하지 않음"),
                    ("primary", "선택 클립보드"),
                    ("clipboard", "시스템 클립보드"),
                    ("both", "둘 다"),
                ]),
                // 실제 기본값(config.rs)과 같게: macOS·리눅스는 선택 클립보드, 그 밖(윈도우)은 끔(Ghostty와 같음, #1145)
                default: if cfg!(any(target_os = "macos", target_os = "linux")) {
                    "primary"
                } else {
                    "none"
                },
            },
            Item {
                key: "mouse-hide-while-typing",
                title: "입력 중 마우스 포인터 숨김",
                help: "글을 치는 동안 마우스 포인터를 감춥니다",
                kind: Kind::Bool,
                default: "false",
            },
            Item {
                key: "clipboard-paste-protection",
                title: "붙여넣기 보호",
                help: "줄바꿈이 든 글을 괄호 붙여넣기 없이 붙이면 먼저 묻습니다",
                kind: Kind::Bool,
                default: "true",
            },
            Item {
                key: "mouse-scroll-multiplier",
                title: "휠 배율",
                help: "수 하나(둘 다) 또는 discrete:3,precision:1처럼 마우스 휠과 트랙패드를 따로 적습니다",
                kind: Kind::Text,
                default: "discrete:3,precision:1",
            },
            Item {
                key: "cursor-click-to-move",
                title: "클릭으로 커서 옮기기",
                help: "셸이 알려 주는 프롬프트에서 글자 자리를 누르면 커서를 그리로 옮깁니다",
                kind: Kind::Bool,
                default: "true",
            },
            Item {
                key: "clipboard-trim-trailing-spaces",
                title: "복사 때 줄 끝 공백 지우기",
                help: "복사하는 글의 줄 끝 공백과 탭을 지웁니다",
                kind: Kind::Bool,
                default: "true",
            },
        ],
    },
    Group {
        id: "notify",
        title: "알림",
        symbol: "bell",
        items: &[
            Item {
                key: "notify-on-command-finish",
                title: "명령이 끝나면 알림",
                help: "기본은 창을 보고 있지 않을 때 10초 넘게 걸린 명령만 데스크톱 알림을 띄웁니다. 고르면 아래 두 항목을 따릅니다",
                kind: Kind::Enum(&[
                    ("", "기본"),
                    ("never", "알리지 않음"),
                    ("unfocused", "그 칸을 보고 있지 않을 때"),
                    ("always", "늘"),
                ]),
                default: "",
            },
            Item {
                key: "notify-on-command-finish-action",
                title: "알리는 방법",
                help: "위에서 알림을 고른 경우에 벨을 울릴지, 데스크톱 알림을 띄울지 정합니다",
                kind: Kind::Enum(&[
                    ("bell,no-notify", "벨"),
                    ("no-bell,notify", "데스크톱 알림"),
                    ("bell,notify", "둘 다"),
                ]),
                default: "bell,no-notify",
            },
            Item {
                key: "notify-on-command-finish-after",
                title: "알릴 최소 시간",
                help: "명령이 이만큼 이상 걸려야 알립니다. 5s, 1m30s처럼 적습니다",
                kind: Kind::Text,
                default: "5s",
            },
        ],
    },
    Group {
        id: "quick",
        title: "퀵 터미널",
        symbol: "rectangle.topthird.inset.filled",
        items: &[
            Item {
                key: "quick-terminal-position",
                title: "붙는 가장자리",
                help: "다음에 퀵 터미널을 띄울 때부터 적용합니다",
                kind: Kind::Enum(&[
                    ("top", "위"),
                    ("bottom", "아래"),
                    ("left", "왼쪽"),
                    ("right", "오른쪽"),
                    ("center", "가운데"),
                ]),
                default: "top",
            },
            Item {
                key: "quick-terminal-screen",
                title: "뜨는 화면",
                help: "다음에 퀵 터미널을 띄울 때부터 적용합니다",
                kind: Kind::Enum(&[
                    ("main", "앞에 있는 창의 화면"),
                    ("mouse", "마우스가 있는 화면"),
                    ("macos-menu-bar", "메뉴 막대가 있는 화면"),
                ]),
                default: "main",
            },
            Item {
                key: "quick-terminal-animation-duration",
                title: "움직임 길이(초)",
                help: "들어오고 나가는 움직임의 길이입니다. 0이면 움직이지 않습니다",
                kind: num(0.0, 5.0, 0.05),
                default: "0.2",
            },
        ],
    },
    Group {
        id: "update",
        title: "업데이트",
        symbol: "arrow.triangle.2.circlepath",
        items: &[Item {
            key: "auto-update",
            title: "새 판 확인",
            help: "하루에 한 번 새 판이 나왔는지 봅니다. 정하지 않으면 두 번째 실행에서 한 번 묻습니다. 설치는 Homebrew가 합니다",
            kind: Kind::Enum(&[("check", "새 판 알림"), ("download", "미리 받아 두기"), ("off", "끔")]),
            default: "check",
        }],
    },
];

/// 사용자 설정에서 읽은 `키 = 값` 줄(적힌 차례대로)
pub type UserEntries<'a> = &'a [(String, String)];

/// 지금 값: 사용자 파일에 적혀 있으면 그 값(같은 키가 여럿이면 마지막 줄이 이김, 쌓는 `font-family`는 첫 줄), 아니면 기본값.
/// `font-codepoint-map`은 한글 범위 줄(설정 창이 적은 줄)의 글꼴 이름만 값으로 본다
fn current<'a>(key: &str, user: UserEntries<'a>) -> Option<String> {
    if key == crate::config_edit::HANGUL_KEY {
        return user
            .iter()
            .rev()
            .filter(|(k, _)| k == key)
            .find_map(|(_, v)| crate::config_edit::hangul_family(v));
    }
    current_plain(key, user).map(str::to_string)
}

fn current_plain<'a>(key: &str, user: UserEntries<'a>) -> Option<&'a str> {
    let mut hits = user.iter().filter(|(k, _)| k == key).map(|(_, v)| v.as_str());
    if key == "font-family" {
        hits.next()
    } else {
        hits.next_back()
    }
}

/// 테마 파일 글에서 카드·미리보기용 색을 뽑는다(#1106): 바탕·글자·커서(적혀 있으면)·팔레트 1~6번(`#rrggbb`).
/// 테마가 정하지 않은 색은 깨비 기본 테마 값으로 채운다
fn theme_colors(text: &str) -> Value {
    let base = Theme::ghostty_default();
    let (mut bg, mut fg, mut cursor) = (base.background, base.foreground, None);
    let mut pal = base.palette;
    for line in text.lines() {
        let Some((k, v)) = line.trim().split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "background" => bg = Rgb::parse_color(v).unwrap_or(bg),
            "foreground" => fg = Rgb::parse_color(v).unwrap_or(fg),
            "cursor-color" => cursor = Rgb::parse_color(v).or(cursor),
            "palette" => {
                if let Ok((i, c)) = parse_palette_entry(v)
                    && let Some(slot) = pal.get_mut(i as usize)
                {
                    *slot = c;
                }
            }
            _ => {}
        }
    }
    colors_json(bg, fg, cursor, &pal)
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn colors_json(bg: Rgb, fg: Rgb, cursor: Option<Rgb>, pal: &[Rgb; 16]) -> Value {
    let mut o = json!({"bg": hex(bg), "fg": hex(fg), "palette": pal[1..7].iter().map(|c| hex(*c)).collect::<Vec<_>>()});
    if let Some(c) = cursor {
        o["cursor"] = hex(c).into();
    }
    o
}

/// 설정 창에 줄 JSON. `fonts`는 `(값, 이름)` 목록 뒤쪽(첫 항목 "기본"은 여기서 붙임), `hangul_fonts`는 한글을 가진 글꼴 집안
/// (첫 항목 "자동"은 여기서 붙이고, Pretendard가 있으면 그 바로 뒤에 "추천"으로 올림), `themes`는 테마 이름.
/// `theme_text`는 테마 이름으로 테마 파일 글을 찾아 준다(없으면 그 항목에 색을 싣지 않는다)
pub fn schema_json(
    config_path: &Path,
    user: UserEntries,
    fonts: &[String],
    hangul_fonts: &[String],
    themes: &[String],
    theme_text: &dyn Fn(&str) -> Option<String>,
) -> Value {
    let groups: Vec<Value> = GROUPS
        .iter()
        .map(|g| {
            let items: Vec<Value> = g
                .items
                .iter()
                .map(|it| {
                    let cur = current(it.key, user);
                    let mut o = json!({
                        "key": it.key,
                        "title": it.title,
                        "help": it.help,
                        "default": it.default,
                        "value": cur.as_deref().unwrap_or(it.default),
                        "set": cur.is_some(),
                    });
                    let m = o.as_object_mut().expect("객체");
                    match &it.kind {
                        Kind::Bool => {
                            m.insert("type".into(), "bool".into());
                        }
                        Kind::Number { min, max, step } => {
                            m.insert("type".into(), "number".into());
                            m.insert("min".into(), json!(min));
                            m.insert("max".into(), json!(max));
                            m.insert("step".into(), json!(step));
                        }
                        Kind::Enum(opts) => {
                            m.insert("type".into(), "enum".into());
                            let v: Vec<Value> = opts.iter().map(|(v, t)| json!({"value": v, "title": t})).collect();
                            m.insert("options".into(), v.into());
                        }
                        Kind::Color => {
                            m.insert("type".into(), "color".into());
                        }
                        Kind::Text => {
                            m.insert("type".into(), "string".into());
                        }
                        Kind::Font => {
                            m.insert("type".into(), "font".into());
                            let mut v = vec![json!({"value": "", "title": "JetBrains Mono(기본)"})];
                            v.extend(fonts.iter().map(|f| json!({"value": f, "title": f})));
                            m.insert("options".into(), v.into());
                        }
                        Kind::HangulFont => {
                            // 코드로는 글꼴 목록과 같은 "font" 모양이다(옛 설정 창도 목록으로 보인다)
                            m.insert("type".into(), "font".into());
                            let pretendard = hangul_fonts.iter().find(|f| f.eq_ignore_ascii_case("Pretendard"));
                            // "자동"이 지금 실제로 쓰는 글꼴을 이름 옆에 보인다
                            let auto = format!("자동({})", pretendard.map_or("Apple SD Gothic Neo", |p| p.as_str()));
                            let mut v = vec![json!({"value": "", "title": auto})];
                            if let Some(p) = pretendard {
                                v.push(json!({"value": p, "title": format!("{p} (추천)")}));
                            }
                            v.extend(
                                hangul_fonts
                                    .iter()
                                    .filter(|f| Some(*f) != pretendard)
                                    .map(|f| json!({"value": f, "title": f})),
                            );
                            m.insert("options".into(), v.into());
                        }
                        Kind::Theme => {
                            m.insert("type".into(), "theme".into());
                            let mut v = vec![json!({"value": "", "title": "기본"})];
                            v.extend(themes.iter().map(|t| {
                                let mut o = json!({"value": t, "title": t});
                                if let Some(text) = theme_text(t) {
                                    o["colors"] = theme_colors(&text);
                                }
                                o
                            }));
                            m.insert("options".into(), v.into());
                        }
                    }
                    o
                })
                .collect();
            json!({"id": g.id, "title": g.title, "symbol": g.symbol, "items": items})
        })
        .collect();
    let d = Theme::ghostty_default();
    json!({
        "version": 1,
        "config_path": config_path.to_string_lossy(),
        "default_theme_colors": colors_json(d.background, d.foreground, Some(d.cursor), &d.palette),
        "groups": groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        schema_json(
            Path::new("/x/kkaebi/config"),
            &[],
            &["Menlo".to_string()],
            &[],
            &["Nord".to_string()],
            &|_| None,
        )
    }

    const NORD: &str = "palette = 1=#bf616a\npalette = 2=#a3be8c\npalette = 4=#81a1c1\nbackground = #2e3440\nforeground = #d8dee9\ncursor-color = #eceff4\n";

    fn theme_option(v: &Value, name: &str) -> Value {
        let items = all_items(v);
        let theme = items.iter().find(|i| i["type"] == "theme").unwrap();
        theme["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["value"] == name)
            .unwrap()
            .clone()
    }

    /// #1106: 테마 목록의 항목마다 바탕·글자·커서·팔레트 1~6번 색이 실려 설정 창이 카드와 미리보기를 그린다
    #[test]
    fn 테마_항목에_색이_실린다() {
        let v = schema_json(Path::new("/c"), &[], &[], &[], &["Nord".to_string()], &|n| {
            (n == "Nord").then(|| NORD.to_string())
        });
        let c = &theme_option(&v, "Nord")["colors"];
        assert_eq!(c["bg"], "#2e3440");
        assert_eq!(c["fg"], "#d8dee9");
        assert_eq!(c["cursor"], "#eceff4");
        let pal = c["palette"].as_array().unwrap();
        assert_eq!(pal.len(), 6);
        // 적힌 번호(1·2·4)는 테마 값, 안 적은 번호(3·5·6)는 기본 팔레트 값
        assert_eq!(pal[0], "#bf616a");
        assert_eq!(pal[1], "#a3be8c");
        assert_eq!(pal[2], "#f0c674");
        assert_eq!(pal[3], "#81a1c1");
        // 기본 항목("")과 읽지 못한 테마에는 색이 없다
        assert!(theme_option(&v, "").get("colors").is_none());
        let none = schema_json(Path::new("/c"), &[], &[], &[], &["X".to_string()], &|_| None);
        assert!(theme_option(&none, "X").get("colors").is_none());
    }

    /// 기본 테마(비운 값)의 색은 맨 위 `default_theme_colors`로 준다
    #[test]
    fn 기본_테마_색이_맨_위에_실린다() {
        let v = sample();
        let c = &v["default_theme_colors"];
        assert_eq!(c["bg"], "#282c34");
        assert_eq!(c["fg"], "#ffffff");
        assert_eq!(c["palette"].as_array().unwrap().len(), 6);
    }

    /// 색 없이 이름만 있던 옛 필드는 그대로다(옛 설정 창이 새 JSON을 읽어도 깨지지 않는다)
    #[test]
    fn 옛_필드는_그대로다() {
        let v = schema_json(Path::new("/c"), &[], &[], &[], &["Nord".to_string()], &|_| {
            Some(NORD.to_string())
        });
        let o = theme_option(&v, "Nord");
        assert_eq!(o["title"], "Nord");
        assert_eq!(v["version"], 1);
    }

    fn all_items(v: &Value) -> Vec<&Value> {
        v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["items"].as_array().unwrap())
            .collect()
    }

    /// #1102: 글꼴 설명만 보고도 한글을 무엇으로 그리는지 안다(기본 글꼴 칸에는 고정폭만 고를 수 있어 Pretendard가 없다)
    #[test]
    fn font_family_help_names_the_hangul_fonts() {
        let item = GROUPS
            .iter()
            .flat_map(|g| g.items)
            .find(|i| i.key == "font-family")
            .unwrap();
        assert!(item.help.contains("한글"), "{}", item.help);
        assert!(
            item.help.contains("Pretendard") && item.help.contains("Apple SD Gothic Neo"),
            "{}",
            item.help
        );
    }

    fn hangul_item(v: &Value) -> Value {
        all_items(v)
            .into_iter()
            .find(|i| i["key"] == "font-codepoint-map")
            .expect("한글 글꼴 항목")
            .clone()
    }

    /// #1113: 한글 글꼴 항목은 "자동"이 맨 앞, 깔려 있으면 Pretendard가 그 다음(추천), 나머지는 받은 차례
    #[test]
    fn 한글_글꼴_목록은_자동_다음에_pretendard가_맨_위다() {
        let fams = [
            "Apple SD Gothic Neo".to_string(),
            "Noto Sans KR".to_string(),
            "pretendard".to_string(),
        ];
        let v = schema_json(Path::new("/c"), &[], &[], &fams, &[], &|_| None);
        let it = hangul_item(&v);
        assert_eq!(
            (it["title"].as_str(), it["type"].as_str()),
            (Some("한글 글꼴"), Some("font"))
        );
        let o = it["options"].as_array().unwrap();
        assert_eq!(o[0], json!({"value": "", "title": "자동(pretendard)"}));
        assert_eq!(o[1], json!({"value": "pretendard", "title": "pretendard (추천)"}));
        assert_eq!(o[2]["value"], "Apple SD Gothic Neo");
        assert_eq!(o[3]["value"], "Noto Sans KR");
        assert_eq!(o.len(), 4);
        // Pretendard가 없으면 "자동" 다음이 바로 목록
        let v = schema_json(Path::new("/c"), &[], &[], &fams[..2], &[], &|_| None);
        let o = hangul_item(&v)["options"].as_array().unwrap().clone();
        assert_eq!(o.len(), 3);
        assert_eq!(o[0]["title"], "자동(Apple SD Gothic Neo)");
        assert!(o.iter().all(|e| !e["title"].as_str().unwrap().contains("추천")));
    }

    /// #1113: 지금 값은 설정 파일에서 한글 범위 줄을 알아보고 읽는다. 손으로 적은 다른 font-codepoint-map 줄은 값이 아니다
    #[test]
    fn 한글_글꼴_지금_값은_한글_범위_줄에서_읽는다() {
        let mine = "U+1100-U+11FF,U+3130-U+318F,U+A960-U+A97F,U+AC00-U+D7FF=Noto Sans KR".to_string();
        let other = "U+E0A0-U+E0B3=Symbols Nerd Font Mono".to_string();
        let entry = |v: &String| ("font-codepoint-map".to_string(), v.clone());
        let item =
            |user: &[(String, String)]| hangul_item(&schema_json(Path::new("/c"), user, &[], &[], &[], &|_| None));
        let none = item(&[entry(&other)]);
        assert_eq!((none["value"].as_str(), none["set"].as_bool()), (Some(""), Some(false)));
        let some = item(&[entry(&other), entry(&mine)]);
        assert_eq!(
            (some["value"].as_str(), some["set"].as_bool()),
            (Some("Noto Sans KR"), Some(true))
        );
        // 우리 줄이 둘이면 마지막이 이긴다
        let two = item(&[
            entry(&mine),
            entry(&"U+1100-U+11FF,U+3130-U+318F,U+A960-U+A97F,U+AC00-U+D7FF=Menlo".to_string()),
        ]);
        assert_eq!(two["value"], "Menlo");
    }

    /// #1113: 기본 글꼴 칸 설명이 한글 글꼴 칸을 가리킨다
    #[test]
    fn font_family_help_points_to_the_hangul_font_item() {
        let item = GROUPS
            .iter()
            .flat_map(|g| g.items)
            .find(|i| i.key == "font-family")
            .unwrap();
        assert!(item.help.contains("한글 글꼴"), "{}", item.help);
        let h = GROUPS
            .iter()
            .flat_map(|g| g.items)
            .find(|i| i.key == "font-codepoint-map")
            .unwrap();
        assert!(
            h.help.contains("Pretendard") && h.help.contains("Apple SD Gothic Neo"),
            "{}",
            h.help
        );
    }

    #[test]
    fn 최상위_필드와_탭이_계약대로다() {
        let v = sample();
        assert_eq!(v["version"], 1);
        assert_eq!(v["config_path"], "/x/kkaebi/config");
        let ids: Vec<_> = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                "font",
                "appearance",
                "cursor",
                "window",
                "shell",
                "input",
                "notify",
                "quick",
                "update"
            ]
        );
        for g in v["groups"].as_array().unwrap() {
            for f in ["id", "title", "symbol", "items"] {
                assert!(g.get(f).is_some(), "{f}");
            }
        }
    }

    #[test]
    fn 항목마다_공통_필드가_있고_종류마다_필수_필드가_있다() {
        let v = sample();
        let items = all_items(&v);
        assert!(items.len() >= 20, "{}", items.len());
        for it in items {
            for f in ["key", "title", "help", "type", "default", "value"] {
                assert!(it[f].is_string(), "{} {f}", it["key"]);
            }
            assert!(it["set"].is_boolean());
            match it["type"].as_str().unwrap() {
                "number" => {
                    let (mn, mx, st) = (it["min"].as_f64(), it["max"].as_f64(), it["step"].as_f64());
                    assert!(mn.is_some() && mx.is_some() && st.is_some(), "{}", it["key"]);
                    assert!(mn < mx && st.unwrap() > 0.0);
                }
                "enum" | "font" | "theme" => {
                    let o = it["options"].as_array().unwrap();
                    assert!(!o.is_empty());
                    for e in o {
                        assert!(e["value"].is_string() && e["title"].is_string());
                    }
                }
                "bool" | "string" | "color" => {}
                t => panic!("모르는 type {t}"),
            }
        }
    }

    #[test]
    fn 창_묶음에_탭_설정_셋이_있고_값은_설정_키_값_그대로다() {
        let win = GROUPS.iter().find(|g| g.id == "window").unwrap();
        for (key, want, default) in [
            ("window-close-tab-focus", &["right", "left"][..], "right"),
            ("window-new-tab-position", &["current", "end"][..], "current"),
            ("window-show-tab-bar", &["auto", "always", "never"][..], "auto"),
        ] {
            let it = win
                .items
                .iter()
                .find(|i| i.key == key)
                .unwrap_or_else(|| panic!("{key} 없음"));
            let Kind::Enum(opts) = &it.kind else {
                panic!("{key} enum 아님")
            };
            let vals: Vec<&str> = opts.iter().map(|(v, _)| *v).collect();
            assert_eq!(vals, want, "{key}");
            assert_eq!(it.default, default, "{key}");
        }
    }

    /// #1142: 설정 창은 설명을 마크다운으로 그리지 않는다: 백틱을 넣으면 화면에 그대로 찍힌다
    #[test]
    fn 설명에_백틱이_없다() {
        for g in GROUPS {
            for it in g.items {
                assert!(!it.help.contains('`'), "{}: {}", it.key, it.help);
            }
        }
    }

    /// #1142: 설정 창이 넓힌 키가 제 묶음에 있고, 고르는 값은 설정 해석기가 받는 값 그대로다
    #[test]
    fn 넓힌_키가_묶음에_있고_값은_설정_키_값_그대로다() {
        enum K {
            Bool,
            Num(f64, f64),
            Text,
            Enum(&'static [&'static str]),
        }
        use K::*;
        let want: &[(&str, &str, K, &str)] = &[
            ("font", "adjust-cell-height", Text, ""),
            ("font", "adjust-cell-width", Text, ""),
            (
                "appearance",
                "macos-icon",
                Enum(&[
                    "official",
                    "blueprint",
                    "chalkboard",
                    "microchip",
                    "glass",
                    "holographic",
                    "paper",
                    "retro",
                    "xray",
                ]),
                "official",
            ),
            ("appearance", "minimum-contrast", Num(1.0, 21.0), "1"),
            ("appearance", "bold-is-bright", Bool, "false"),
            (
                "appearance",
                "window-padding-balance",
                Enum(&["true", "equal", "false"]),
                "true",
            ),
            ("appearance", "background-image", Text, ""),
            ("appearance", "background-image-opacity", Num(0.0, 1.0), "1"),
            ("window", "window-width", Text, ""),
            ("window", "window-height", Text, ""),
            ("shell", "command", Text, ""),
            ("shell", "working-directory", Text, "inherit"),
            (
                "shell",
                "shell-integration",
                Enum(&[
                    "detect",
                    "none",
                    "zsh",
                    "bash",
                    "fish",
                    "nushell",
                    "elvish",
                    "powershell",
                ]),
                "detect",
            ),
            (
                "shell",
                "scrollback-limit-bytes",
                Num(1_000_000.0, 500_000_000.0),
                "10000000",
            ),
            ("input", "mouse-scroll-multiplier", Text, "discrete:3,precision:1"),
            ("input", "cursor-click-to-move", Bool, "true"),
            ("input", "clipboard-trim-trailing-spaces", Bool, "true"),
            (
                "notify",
                "notify-on-command-finish",
                Enum(&["", "never", "unfocused", "always"]),
                "",
            ),
            (
                "notify",
                "notify-on-command-finish-action",
                Enum(&["bell,no-notify", "no-bell,notify", "bell,notify"]),
                "bell,no-notify",
            ),
            ("notify", "notify-on-command-finish-after", Text, "5s"),
            (
                "quick",
                "quick-terminal-position",
                Enum(&["top", "bottom", "left", "right", "center"]),
                "top",
            ),
            (
                "quick",
                "quick-terminal-screen",
                Enum(&["main", "mouse", "macos-menu-bar"]),
                "main",
            ),
            ("quick", "quick-terminal-animation-duration", Num(0.0, 5.0), "0.2"),
        ];
        for (group, key, kind, default) in want {
            let g = GROUPS
                .iter()
                .find(|g| g.id == *group)
                .unwrap_or_else(|| panic!("{group} 묶음 없음"));
            let it = g
                .items
                .iter()
                .find(|i| i.key == *key)
                .unwrap_or_else(|| panic!("{key}가 {group} 묶음에 없음"));
            assert_eq!(it.default, *default, "{key} 기본값");
            match (kind, &it.kind) {
                (Bool, Kind::Bool) | (Text, Kind::Text) => {}
                (Num(lo, hi), Kind::Number { min, max, .. }) => assert_eq!((lo, hi), (min, max), "{key} 범위"),
                (Enum(vals), Kind::Enum(opts)) => {
                    let got: Vec<&str> = opts.iter().map(|(v, _)| *v).collect();
                    assert_eq!(&got, vals, "{key} 값");
                }
                _ => panic!("{key}의 입력 모양이 다름"),
            }
        }
    }

    /// #1141: `window-theme`은 모양 묶음의 테마 바로 뒤에 있고 값은 설정 키 값 그대로다
    #[test]
    fn 창_테마가_모양_묶음의_테마_바로_뒤에_있다() {
        let g = GROUPS.iter().find(|g| g.id == "appearance").unwrap();
        let keys: Vec<&str> = g.items.iter().map(|i| i.key).collect();
        let t = keys.iter().position(|k| *k == "theme").unwrap();
        assert_eq!(keys.get(t + 1), Some(&"window-theme"), "{keys:?}");
        let it = &g.items[t + 1];
        let Kind::Enum(opts) = &it.kind else {
            panic!("enum 아님")
        };
        let vals: Vec<&str> = opts.iter().map(|(v, _)| *v).collect();
        assert_eq!(vals, ["auto", "system", "light", "dark"]);
        assert_eq!(it.default, "auto");
    }

    /// #1170: 배경 불투명도·흐림은 모양 묶음 맨 앞(테마 카드 목록 위)에 있다. 테마 목록 뒤에 두면
    /// 보통 창 높이에서 화면 밖이라 "투명도 설정이 없다"로 보였다
    #[test]
    fn 배경_불투명도와_흐림이_모양_묶음_맨_앞에_있다() {
        let g = GROUPS.iter().find(|g| g.id == "appearance").unwrap();
        let keys: Vec<&str> = g.items.iter().map(|i| i.key).collect();
        assert_eq!(
            keys[..4],
            ["background-opacity", "background-blur", "theme", "window-theme"],
            "{keys:?}"
        );
    }

    #[test]
    fn 글꼴과_테마_목록_첫_항목은_기본이다() {
        let v = sample();
        let items = all_items(&v);
        let font = items.iter().find(|i| i["type"] == "font").unwrap();
        assert_eq!(
            font["options"][0],
            json!({"value": "", "title": "JetBrains Mono(기본)"})
        );
        assert_eq!(font["options"][1]["value"], "Menlo");
        let theme = items.iter().find(|i| i["type"] == "theme").unwrap();
        assert_eq!(theme["options"][0], json!({"value": "", "title": "기본"}));
        assert_eq!(theme["options"][1]["value"], "Nord");
    }

    #[test]
    fn 키는_겹치지_않고_모두_깨비가_아는_키이며_기본값이_해석기를_통과한다() {
        let mut seen = std::collections::HashSet::new();
        for g in GROUPS {
            for it in g.items {
                assert!(seen.insert(it.key), "겹침 {}", it.key);
                crate::config_edit::check_value(it.key, it.default)
                    .unwrap_or_else(|e| panic!("{} 기본값 {:?}: {e}", it.key, it.default));
                // 고를 수 있는 값도 모두 해석기를 통과한다
                if let Kind::Enum(opts) = &it.kind {
                    assert!(
                        opts.iter().any(|(v, _)| *v == it.default),
                        "{} 기본값이 목록에 없음",
                        it.key
                    );
                    for (v, _) in *opts {
                        crate::config_edit::check_value(it.key, v).unwrap_or_else(|e| panic!("{} {v:?}: {e}", it.key));
                    }
                }
                if let Kind::Number { min, max, .. } = it.kind {
                    for n in [min, max] {
                        crate::config_edit::check_value(it.key, &n.to_string())
                            .unwrap_or_else(|e| panic!("{} {n}: {e}", it.key));
                    }
                }
            }
        }
    }

    #[test]
    fn 기본값은_깨비의_실제_기본값과_같다() {
        let shown = crate::Config::default().render();
        for g in GROUPS {
            for it in g.items {
                // 글꼴은 빈 값이 넣어 둔 글꼴을 뜻한다(render가 설명 주석을 붙임)
                if matches!(it.kind, Kind::Font | Kind::HangulFont) {
                    continue;
                }
                let Some(line) = shown.lines().find(|l| l.starts_with(&format!("{} = ", it.key))) else {
                    continue;
                };
                let actual = line.split_once(" = ").unwrap().1.split("  #").next().unwrap().trim();
                let expect = match &it.kind {
                    // `10,10` 꼴이면 첫 값
                    Kind::Number { .. } => actual.split(',').next().unwrap(),
                    _ => actual,
                };
                let same = match (&it.kind, expect.parse::<f64>(), it.default.parse::<f64>()) {
                    (Kind::Number { .. }, Ok(a), Ok(b)) => (a - b).abs() < 1e-6,
                    _ => expect == it.default,
                };
                assert!(same, "{}: 기본 {:?}, 실제 {:?}", it.key, it.default, actual);
            }
        }
    }

    #[test]
    fn 적힌_값은_value와_set에_나온다() {
        let user = vec![
            ("font-size".to_string(), "18".to_string()),
            ("font-size".to_string(), "20".to_string()),
            ("font-family".to_string(), "Menlo".to_string()),
            ("font-family".to_string(), "Courier".to_string()),
        ];
        let v = schema_json(Path::new("/c"), &user, &[], &[], &[], &|_| None);
        let items = all_items(&v);
        let size = items.iter().find(|i| i["key"] == "font-size").unwrap();
        assert_eq!(
            (size["value"].as_str(), size["set"].as_bool()),
            (Some("20"), Some(true))
        );
        let fam = items.iter().find(|i| i["key"] == "font-family").unwrap();
        assert_eq!(fam["value"], "Menlo");
        let th = items.iter().find(|i| i["key"] == "font-thicken").unwrap();
        assert_eq!(
            (th["value"].as_str(), th["set"].as_bool()),
            (Some("false"), Some(false))
        );
    }
}
