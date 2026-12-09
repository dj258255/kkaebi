//! macOS 메뉴 막대(#34). 항목을 누르면 키 묶음과 같은 동작을 부른다.
//! 항목에는 지금 키 묶음의 단축키를 달아 보인다(#1114, Ghostty `syncMenuShortcuts`처럼): 창이 하나도 없어도 메뉴 단축키가 받는다.
//! 설정의 keybind가 바뀌면 메뉴도 다시 맞춘다. 단축키는 Cmd(super)가 낀 단순한 묶음만 단다(`accelerators`)

use crate::keymap::{Action, SplitTarget};
use crate::split::Direction;

/// 메뉴 항목 id → 동작. "settings"는 설정 창(없으면 파일 열기), "settings_file"은 설정 파일 열기
pub fn action_for(id: &str) -> Option<MenuCommand> {
    Some(match id {
        "settings" => MenuCommand::Action(Action::OpenConfig),
        "settings_file" => MenuCommand::OpenSettings,
        "update_check" => MenuCommand::CheckForUpdates,
        "reload_config" => MenuCommand::Action(Action::ReloadConfig),
        "new_tab" => MenuCommand::Action(Action::NewTab),
        "new_window" => MenuCommand::Action(Action::NewWindow),
        "close_surface" => MenuCommand::Action(Action::CloseSurface),
        "close_tab" => MenuCommand::Action(Action::CloseTab),
        "split_right" => MenuCommand::Action(Action::NewSplit(Some(Direction::Right))),
        "split_down" => MenuCommand::Action(Action::NewSplit(Some(Direction::Down))),
        "split_prev" => MenuCommand::Action(Action::GotoSplit(SplitTarget::Previous)),
        "split_next" => MenuCommand::Action(Action::GotoSplit(SplitTarget::Next)),
        "split_zoom" => MenuCommand::Action(Action::ToggleSplitZoom),
        "split_equalize" => MenuCommand::Action(Action::EqualizeSplits),
        "quick_terminal" => MenuCommand::Action(Action::ToggleQuickTerminal),
        "surface_title" => MenuCommand::Action(Action::PromptSurfaceTitle),
        "tab_title" => MenuCommand::Action(Action::PromptTabTitle),
        "window_title" => MenuCommand::Action(Action::PromptWindowTitle),
        "save_session" => MenuCommand::Action(Action::SaveAsSession(None)),
        "copy" => MenuCommand::Action(Action::Copy(bt_term::CopyFormat::Mixed)),
        "paste" => MenuCommand::Action(Action::Paste),
        "paste_selection" => MenuCommand::Action(Action::PasteSelection),
        "paste_history" => MenuCommand::Action(Action::PasteFromHistory),
        "unicode_input" => MenuCommand::Action(Action::UnicodeInput),
        "select_all" => MenuCommand::Action(Action::SelectAll),
        "clear_screen" => MenuCommand::Action(Action::ClearScreen),
        "bigger" => MenuCommand::Action(Action::FontBigger(1.0)),
        "smaller" => MenuCommand::Action(Action::FontSmaller(1.0)),
        "reset_font" => MenuCommand::Action(Action::FontReset),
        "prompt_up" => MenuCommand::Action(Action::JumpToPrompt(-1)),
        "prompt_down" => MenuCommand::Action(Action::JumpToPrompt(1)),
        "next_tab" => MenuCommand::Action(Action::NextTab),
        "prev_tab" => MenuCommand::Action(Action::PrevTab),
        "quit" => MenuCommand::Action(Action::Quit),
        // 앱 전체의 보안 키보드 입력(#258). 키 묶음 `toggle_secure_input`(초점 칸 하나)과 다르다
        "secure_input" => MenuCommand::ToggleSecureKeyboardEntry,
        "default_terminal" => MenuCommand::SetDefaultTerminal,
        // 오른쪽 클릭 메뉴(#278)만 쓰는 항목
        "split_left" => MenuCommand::Action(Action::NewSplit(Some(Direction::Left))),
        "split_up" => MenuCommand::Action(Action::NewSplit(Some(Direction::Up))),
        "reset_terminal" => MenuCommand::Action(Action::Reset),
        // 창 메뉴의 "항상 위에 띄우기"(#853, Ghostty `floatOnTop`). 키 묶음 `toggle_window_float_on_top`과 같은 동작이다
        "float_on_top" => MenuCommand::Action(Action::ToggleFloatOnTop),
        "toggle_readonly" => MenuCommand::Action(Action::ToggleReadonly),
        // 탭 오른쪽 단추 메뉴의 색(#852)
        other => MenuCommand::Action(match group_action(other) {
            Some(a) => a,
            None => Action::SetTabColor(crate::tabcolor::TabColor::from_menu_id(other)?),
        }),
    })
}

/// 탭 묶음 항목(#933)의 id → 동작. 탭 메뉴의 `tab_group_*`는 지금 탭의 묶음에, 머리표 메뉴의 `chip_<번호>_*`는 그 번호의 묶음에 한다
fn group_action(id: &str) -> Option<Action> {
    use crate::tabbundle::BundleOp;
    use crate::tabcolor::TabColor;
    let color = |key: &str| TabColor::from_key(key).map(BundleOp::Color);
    match id {
        "tab_group_new" => return Some(Action::NewTabGroup),
        "tab_group_leave" => return Some(Action::LeaveTabGroup),
        "tab_group_join" => return Some(Action::JoinTabGroup),
        "tab_group_rename" => return Some(Action::TabGroup(None, BundleOp::Rename)),
        "tab_group_toggle" => return Some(Action::TabGroup(None, BundleOp::Toggle)),
        _ => {}
    }
    if let Some(key) = id.strip_prefix("tab_group_color_") {
        return Some(Action::TabGroup(None, color(key)?));
    }
    let (num, op) = id.strip_prefix("chip_")?.split_once('_')?;
    let bundle: crate::tabbundle::Id = num.parse().ok()?;
    let op = match op {
        "toggle" => BundleOp::Toggle,
        "rename" => BundleOp::Rename,
        "dissolve" => BundleOp::Dissolve,
        other => color(other.strip_prefix("color_")?)?,
    };
    Some(Action::TabGroup(Some(bundle), op))
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuCommand {
    Action(Action),
    OpenSettings,
    /// 앱 메뉴의 보안 키보드 입력(앱 전체로 켜고 끈다)
    ToggleSecureKeyboardEntry,
    /// 앱 메뉴의 "기본 터미널로 지정"(#859)
    SetDefaultTerminal,
    /// 앱 메뉴의 "업데이트 확인…"(#1082): 새 판이 있는지 바로 본다
    CheckForUpdates,
}

/// 단축키를 다는 메뉴 항목의 id. 보안 키보드 입력("secure_input")은 앱 전체 설정이라 키 묶음 `toggle_secure_input`(칸 하나)과
/// 달라서, 설정 파일 열기·기본 터미널 지정은 키 묶음 동작이 없어서 뺀다. 전체 화면은 Ghostty처럼 뺀다(macOS 기본 전체 화면 단축키를 막는다)
#[cfg(target_os = "macos")]
pub const ACCEL_IDS: &[&str] = &[
    "update_check",
    "settings",
    "reload_config",
    "quit",
    "new_window",
    "new_tab",
    "split_right",
    "split_down",
    "close_surface",
    "close_tab",
    "surface_title",
    "tab_title",
    "window_title",
    "save_session",
    "copy",
    "paste",
    "paste_selection",
    "paste_history",
    "unicode_input",
    "select_all",
    "clear_screen",
    "bigger",
    "smaller",
    "reset_font",
    "prompt_up",
    "prompt_down",
    "next_tab",
    "prev_tab",
    "split_next",
    "split_prev",
    "split_zoom",
    "split_equalize",
    "quick_terminal",
    "float_on_top",
];

/// 메뉴 항목에 단 단축키 목록(항목 id, 단축키). 키 묶음이 바뀌었는지 견줄 때 쓴다
#[cfg(target_os = "macos")]
pub type Accels = Vec<(&'static str, muda::accelerator::Accelerator)>;

/// 메뉴 항목 id에 걸린 키 묶음 동작(업데이트 확인은 메뉴에서는 따로 가지만 키 묶음에서는 `check_for_updates` 동작이다)
#[cfg(target_os = "macos")]
fn accel_action(id: &str) -> Option<Action> {
    if id == "update_check" {
        return Some(Action::CheckForUpdates);
    }
    match action_for(id)? {
        MenuCommand::Action(a) => Some(a),
        _ => None,
    }
}

/// 트리거 하나를 메뉴 단축키로. 메뉴가 가로채도 괜찮은 것만 바꾼다: Cmd(super)가 낀 묶음.
/// Cmd 없는 묶음(맨 글자, Ctrl·Alt 조합)은 터미널 안 프로그램이 받아야 하므로 메뉴에 달지 않는다.
/// 메뉴가 못 다는 키(Tab, Backspace, Delete, 숫자패드, 모르는 이름)도 없다
#[cfg(target_os = "macos")]
pub fn accelerator_for(t: &crate::keymap::Trigger) -> Option<muda::accelerator::Accelerator> {
    use muda::accelerator::{Accelerator, Code, Modifiers};
    if !t.mods.sup {
        return None;
    }
    let code = match t.key.as_str() {
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_lowercase() => letter_code(k.as_bytes()[0]),
        "+" => Code::NumpadAdd,
        "comma" => Code::Comma,
        "period" => Code::Period,
        "slash" => Code::Slash,
        "semicolon" => Code::Semicolon,
        "quote" => Code::Quote,
        "backquote" => Code::Backquote,
        "minus" => Code::Minus,
        "equal" => Code::Equal,
        "bracket_left" => Code::BracketLeft,
        "bracket_right" => Code::BracketRight,
        "backslash" => Code::Backslash,
        "space" => Code::Space,
        "enter" => Code::Enter,
        "escape" => Code::Escape,
        "arrow_up" => Code::ArrowUp,
        "arrow_down" => Code::ArrowDown,
        "arrow_left" => Code::ArrowLeft,
        "arrow_right" => Code::ArrowRight,
        "page_up" => Code::PageUp,
        "page_down" => Code::PageDown,
        "home" => Code::Home,
        "end" => Code::End,
        "insert" => Code::Insert,
        k => digit_code(k).or_else(|| function_code(k))?,
    };
    let mut mods = Modifiers::SUPER;
    if t.mods.shift {
        mods |= Modifiers::SHIFT;
    }
    if t.mods.alt {
        mods |= Modifiers::ALT;
    }
    if t.mods.ctrl {
        mods |= Modifiers::CONTROL;
    }
    Some(Accelerator::new(Some(mods), code))
}

#[cfg(target_os = "macos")]
fn letter_code(c: u8) -> muda::accelerator::Code {
    use muda::accelerator::Code::*;
    const LETTERS: [muda::accelerator::Code; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR,
        KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    LETTERS[(c - b'a') as usize]
}

#[cfg(target_os = "macos")]
fn digit_code(k: &str) -> Option<muda::accelerator::Code> {
    use muda::accelerator::Code::*;
    Some(match k.strip_prefix("digit_")? {
        "0" => Digit0,
        "1" => Digit1,
        "2" => Digit2,
        "3" => Digit3,
        "4" => Digit4,
        "5" => Digit5,
        "6" => Digit6,
        "7" => Digit7,
        "8" => Digit8,
        "9" => Digit9,
        _ => return None,
    })
}

#[cfg(target_os = "macos")]
fn function_code(k: &str) -> Option<muda::accelerator::Code> {
    use muda::accelerator::Code::*;
    const F: [muda::accelerator::Code; 24] = [
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24,
    ];
    let n: usize = k.strip_prefix('f')?.parse().ok()?;
    (1..=24).contains(&n).then(|| F[n - 1])
}

/// 초점 창의 키 상태(#1119). 메뉴 단축키는 창의 키 처리보다 먼저 ⌘ 키를 가져가므로, 창이 키를 직접 받아야 하는 동안은 내려 둔다
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WindowKeyState {
    /// 그 창이 키 초점을 가졌다(아니면 키가 창으로 오지 않으니 메뉴가 받는다: 창이 없거나 안 보일 때, #1114)
    pub focused: bool,
    /// 확인 막대·명령 팔레트·검색 막대·제목 막대·힌트처럼 키를 모두 받는 막대가 열렸다
    pub bar_open: bool,
    /// 키 테이블(복사 모드 포함)이 켜졌다. 테이블의 묶음과 `catch_all`이 ⌘ 키도 받는다
    pub key_table: bool,
    /// 키 순서(`a>b`)의 앞 키를 받고 다음 키를 기다린다
    pub sequence_pending: bool,
}

/// 메뉴 단축키를 내려 두고 ⌘ 키를 창의 키 처리에 맡길 때인가(Ghostty는 surface 뷰의 `performKeyEquivalent`가 순서·테이블을 먼저 본다)
#[cfg(any(target_os = "macos", test))]
pub fn window_takes_cmd_keys(s: WindowKeyState) -> bool {
    s.focused && (s.bar_open || s.key_table || s.sequence_pending)
}

/// 지금 키 묶음에서 메뉴 항목마다 달 단축키(Ghostty `syncMenuShortcut`: 항목의 동작에 걸린 묶음 하나).
/// 같은 동작에 묶음이 여럿이면 가장 나중에 정한 것을 고른다(Ghostty `Set.getTrigger`). 나중 것이 메뉴에 못 달리는 꼴이면
/// 그다음으로 나중 것을 쓴다. 없으면 달지 않는다(unbind하면 지운다)
#[cfg(target_os = "macos")]
pub fn accelerators(km: &crate::keymap::Keymap) -> Accels {
    ACCEL_IDS
        .iter()
        .filter_map(|id| {
            let action = accel_action(id)?;
            km.menu_triggers_for(&action)
                .into_iter()
                .find_map(accelerator_for)
                .map(|a| (*id, a))
        })
        .collect()
}

#[cfg(target_os = "macos")]
/// 메뉴와, 상태를 맞추려고 따로 들고 있을 보안 키보드 입력 항목·항상 위에 띄우기 항목·"기본 터미널로 지정" 항목.
/// `accels`의 항목에는 그 단축키를 단다
pub fn build(
    secure_on: bool,
    accels: &Accels,
) -> (muda::Menu, muda::CheckMenuItem, muda::CheckMenuItem, muda::MenuItem) {
    use muda::{AboutMetadata, CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
    let accel = |id: &str| accels.iter().find(|(i, _)| *i == id).map(|(_, a)| *a);
    let secure = CheckMenuItem::with_id("secure_input", "보안 키보드 입력", true, secure_on, None);
    let float = CheckMenuItem::with_id("float_on_top", "항상 위에 띄우기", true, false, accel("float_on_top"));
    let default_terminal = MenuItem::with_id("default_terminal", "Kkaebi를 기본 터미널로 지정", true, None);
    let item = |id: &str, text: &str| MenuItem::with_id(id, text, true, accel(id));
    let menu = Menu::new();
    let about = AboutMetadata {
        name: Some("Kkaebi".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        comments: Some("AI 에이전트 시대를 위한 나만의 Rust 터미널".into()),
        ..Default::default()
    };
    let app = Submenu::with_items(
        "Kkaebi",
        true,
        &[
            &PredefinedMenuItem::about(Some("Kkaebi에 관하여"), Some(about)),
            &item("update_check", "업데이트 확인…"),
            &PredefinedMenuItem::separator(),
            &item("settings", "설정…"),
            &item("settings_file", "설정 파일 열기…"),
            &item("reload_config", "설정 다시 읽기"),
            &secure,
            &default_terminal,
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::services(Some("서비스")),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(Some("Kkaebi 가리기")),
            &PredefinedMenuItem::hide_others(Some("기타 가리기")),
            &PredefinedMenuItem::show_all(Some("모두 보기")),
            &PredefinedMenuItem::separator(),
            // 미리 정한 종료 항목은 NSApp이 바로 끝내 닫기 확인을 건너뛴다. 우리 quit 동작으로(⌘Q는 키 묶음에서 온 단축키)
            &item("quit", "Kkaebi 종료"),
        ],
    );
    let shell = Submenu::with_items(
        "셸",
        true,
        &[
            &item("new_window", "새 창"),
            &item("new_tab", "새 탭"),
            &item("split_right", "오른쪽으로 나누기"),
            &item("split_down", "아래로 나누기"),
            &PredefinedMenuItem::separator(),
            &item("close_surface", "닫기"),
            &item("close_tab", "탭 닫기"),
            &PredefinedMenuItem::separator(),
            &item("surface_title", "제목 바꾸기…"),
            &item("tab_title", "탭 제목 바꾸기…"),
            &item("window_title", "창 제목 바꾸기…"),
            &PredefinedMenuItem::separator(),
            &item("save_session", "세션 파일로 저장…"),
        ],
    );
    let edit = Submenu::with_items(
        "편집",
        true,
        &[
            &item("copy", "복사"),
            &item("paste", "붙여넣기"),
            &item("paste_selection", "선택 붙여넣기"),
            &item("paste_history", "붙여넣기 기록…"),
            &item("unicode_input", "유니코드 글자 넣기…"),
            &item("select_all", "모두 고르기"),
            &PredefinedMenuItem::separator(),
            &item("clear_screen", "화면 지우기"),
        ],
    );
    let view = Submenu::with_items(
        "보기",
        true,
        &[
            &item("bigger", "글자 크게"),
            &item("smaller", "글자 작게"),
            &item("reset_font", "글자 크기 처음대로"),
            &PredefinedMenuItem::separator(),
            &item("prompt_up", "앞 프롬프트로"),
            &item("prompt_down", "뒤 프롬프트로"),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::fullscreen(Some("전체 화면")),
        ],
    );
    let window = Submenu::with_items(
        "윈도우",
        true,
        &[
            &PredefinedMenuItem::minimize(Some("최소화")),
            &PredefinedMenuItem::separator(),
            &item("next_tab", "다음 탭"),
            &item("prev_tab", "앞 탭"),
            &PredefinedMenuItem::separator(),
            &item("split_next", "다음 칸"),
            &item("split_prev", "앞 칸"),
            &item("split_zoom", "칸 크게 보기"),
            &item("split_equalize", "칸 크기 고르게"),
            &PredefinedMenuItem::separator(),
            &item("quick_terminal", "퀵 터미널"),
            &PredefinedMenuItem::separator(),
            &float,
        ],
    );
    for sub in [&app, &shell, &edit, &view, &window] {
        let _ = sub.as_ref().map(|s| menu.append(s));
    }
    (menu, secure, float, default_terminal)
}

/// 설정 파일이 없으면 예시가 담긴 파일을 만들고 그 경로를 돌려준다
pub fn ensure_config_file() -> std::io::Result<std::path::PathBuf> {
    let path = bt_core::config::kkaebi_config_path();
    if !path.exists() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, template())?;
    }
    Ok(path)
}

/// 새 설정 파일의 예시. 다시 읽는 키는 OS의 기본 키로 적는다(#1144)
fn template() -> String {
    let reload = crate::app::RELOAD_KEYS;
    format!("# Kkaebi 설정(Ghostty와 같은 문법). 고친 뒤 {reload} 로 다시 읽습니다.\n{TEMPLATE_REST}")
}

const TEMPLATE_REST: &str = "# 지원하는 키: https://github.com/dj258255/kkaebi/blob/main/docs/configuration.md
# 테마 목록: kkaebi --list-themes

# theme = Catppuccin Mocha
# font-family = JetBrains Mono
# font-size = 13
# cursor-style = block
# window-padding-x = 4
# window-padding-y = 4
# macos-option-as-alt = true
# keybind = super+shift+n=new_tab
";

#[cfg(test)]
mod tests {
    use super::*;

    /// #1119: 창이 키를 모두 받는 상태에서는 메뉴 단축키를 내려 둔다. 초점이 없으면(창이 없거나 안 보임) 메뉴가 받는다
    #[test]
    fn window_takes_cmd_keys_only_while_focused_window_owns_the_keyboard() {
        let base = WindowKeyState {
            focused: true,
            ..Default::default()
        };
        assert!(!window_takes_cmd_keys(base), "평소에는 메뉴가 받는다");
        for s in [
            WindowKeyState { bar_open: true, ..base },
            WindowKeyState {
                key_table: true,
                ..base
            },
            WindowKeyState {
                sequence_pending: true,
                ..base
            },
        ] {
            assert!(window_takes_cmd_keys(s), "{s:?}");
            assert!(
                !window_takes_cmd_keys(WindowKeyState { focused: false, ..s }),
                "초점 없음 {s:?}"
            );
        }
    }

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(action_for("new_tab"), Some(MenuCommand::Action(Action::NewTab)));
        assert_eq!(action_for("settings"), Some(MenuCommand::Action(Action::OpenConfig)));
        assert_eq!(action_for("settings_file"), Some(MenuCommand::OpenSettings));
        assert_eq!(action_for("update_check"), Some(MenuCommand::CheckForUpdates));
        assert_eq!(
            action_for("split_down"),
            Some(MenuCommand::Action(Action::NewSplit(Some(Direction::Down))))
        );
        assert_eq!(action_for("quit"), Some(MenuCommand::Action(Action::Quit)));
        assert_eq!(action_for("secure_input"), Some(MenuCommand::ToggleSecureKeyboardEntry));
        assert_eq!(action_for("default_terminal"), Some(MenuCommand::SetDefaultTerminal));
        assert_eq!(
            action_for("paste_selection"),
            Some(MenuCommand::Action(Action::PasteSelection))
        );
        assert_eq!(
            action_for("float_on_top"),
            Some(MenuCommand::Action(Action::ToggleFloatOnTop))
        );
        assert_eq!(
            action_for("paste_history"),
            Some(MenuCommand::Action(Action::PasteFromHistory))
        );
        assert_eq!(
            action_for("unicode_input"),
            Some(MenuCommand::Action(Action::UnicodeInput))
        );
        assert_eq!(action_for("nope"), None);
    }

    #[cfg(target_os = "macos")]
    mod accel {
        use super::super::*;
        use crate::keymap::{Keymap, parse_trigger};
        use muda::accelerator::{Accelerator, Code, Modifiers};

        fn t(s: &str) -> crate::keymap::Trigger {
            parse_trigger(s).unwrap()
        }

        fn accel_of(km: &Keymap, id: &str) -> Option<Accelerator> {
            accelerators(km).into_iter().find(|(i, _)| *i == id).map(|(_, a)| a)
        }

        #[test]
        fn triggers_become_menu_accelerators() {
            let cmd = Modifiers::SUPER;
            assert_eq!(
                accelerator_for(&t("super+comma")),
                Some(Accelerator::new(Some(cmd), Code::Comma))
            );
            assert_eq!(
                accelerator_for(&t("super+shift+t")),
                Some(Accelerator::new(Some(cmd | Modifiers::SHIFT), Code::KeyT))
            );
            assert_eq!(
                accelerator_for(&t("super+alt+w")),
                Some(Accelerator::new(Some(cmd | Modifiers::ALT), Code::KeyW))
            );
            assert_eq!(
                accelerator_for(&t("super+ctrl+equal")),
                Some(Accelerator::new(Some(cmd | Modifiers::CONTROL), Code::Equal))
            );
            assert_eq!(
                accelerator_for(&t("super+0")),
                Some(Accelerator::new(Some(cmd), Code::Digit0))
            );
            assert_eq!(
                accelerator_for(&t("super+9")),
                Some(Accelerator::new(Some(cmd), Code::Digit9))
            );
            assert_eq!(
                accelerator_for(&t("super+f5")),
                Some(Accelerator::new(Some(cmd), Code::F5))
            );
            assert_eq!(
                accelerator_for(&t("super+arrow_up")),
                Some(Accelerator::new(Some(cmd), Code::ArrowUp))
            );
            assert_eq!(
                accelerator_for(&t("super+page_down")),
                Some(Accelerator::new(Some(cmd), Code::PageDown))
            );
            assert_eq!(
                accelerator_for(&t("super+bracket_left")),
                Some(Accelerator::new(Some(cmd), Code::BracketLeft))
            );
            assert_eq!(
                accelerator_for(&t("super+enter")),
                Some(Accelerator::new(Some(cmd), Code::Enter))
            );
            assert_eq!(
                accelerator_for(&t("super++")),
                Some(Accelerator::new(Some(cmd), Code::NumpadAdd))
            );
        }

        #[test]
        fn keys_the_menu_must_not_take_get_no_accelerator() {
            // Cmd가 없는 묶음은 터미널 안 프로그램이 받아야 하는 키다(Ctrl 조합, 맨 글자)
            assert_eq!(accelerator_for(&t("ctrl+t")), None);
            assert_eq!(accelerator_for(&t("ctrl+shift+t")), None);
            assert_eq!(accelerator_for(&t("alt+arrow_left")), None);
            assert_eq!(accelerator_for(&t("shift+page_up")), None);
            assert_eq!(accelerator_for(&t("a")), None);
            assert_eq!(accelerator_for(&t("escape")), None);
            // 메뉴가 못 다는 키
            assert_eq!(accelerator_for(&t("super+tab")), None);
            assert_eq!(accelerator_for(&t("super+backspace")), None);
            assert_eq!(accelerator_for(&t("super+kp_1")), None);
            assert_eq!(accelerator_for(&t("super+catch_all")), None);
            assert_eq!(accelerator_for(&t("super+ㄱ")), None);
        }

        #[test]
        fn every_converted_key_is_one_muda_can_put_in_a_menu() {
            // 메뉴에 못 다는 키가 하나라도 있으면 muda가 메뉴 전체를 못 만든다. 바꾼 키마다 확인한다
            let names = [
                "a",
                "z",
                "digit_0",
                "digit_9",
                "f1",
                "f13",
                "f24",
                "comma",
                "period",
                "slash",
                "semicolon",
                "quote",
                "backquote",
                "minus",
                "equal",
                "bracket_left",
                "bracket_right",
                "backslash",
                "space",
                "enter",
                "escape",
                "arrow_up",
                "arrow_down",
                "arrow_left",
                "arrow_right",
                "page_up",
                "page_down",
                "home",
                "end",
                "insert",
                "+",
            ];
            for n in names {
                let acc = accelerator_for(&t(&format!("super+{n}"))).unwrap_or_else(|| panic!("{n}"));
                let key = muda::accelerator::KeyAccelerator::from(acc).key().clone();
                assert!(
                    matches!(
                        key,
                        muda::accelerator::Key::Character(_)
                            | muda::accelerator::Key::Enter
                            | muda::accelerator::Key::Escape
                            | muda::accelerator::Key::Insert
                            | muda::accelerator::Key::Home
                            | muda::accelerator::Key::End
                            | muda::accelerator::Key::PageUp
                            | muda::accelerator::Key::PageDown
                            | muda::accelerator::Key::ArrowUp
                            | muda::accelerator::Key::ArrowDown
                            | muda::accelerator::Key::ArrowLeft
                            | muda::accelerator::Key::ArrowRight
                    ) || format!("{key:?}").starts_with('F'),
                    "{n}: {key:?}"
                );
            }
        }

        #[test]
        fn default_keymap_puts_shortcuts_on_the_menu() {
            let (km, _) = Keymap::build(&[]);
            let cmd = Modifiers::SUPER;
            assert_eq!(
                accel_of(&km, "settings"),
                Some(Accelerator::new(Some(cmd), Code::Comma))
            );
            assert_eq!(accel_of(&km, "new_tab"), Some(Accelerator::new(Some(cmd), Code::KeyT)));
            assert_eq!(
                accel_of(&km, "new_window"),
                Some(Accelerator::new(Some(cmd), Code::KeyN))
            );
            assert_eq!(accel_of(&km, "quit"), Some(Accelerator::new(Some(cmd), Code::KeyQ)));
            assert_eq!(
                accel_of(&km, "reload_config"),
                Some(Accelerator::new(Some(cmd | Modifiers::SHIFT), Code::Comma))
            );
            // 기본 묶음이 없는 항목은 비워 둔다
            assert_eq!(accel_of(&km, "update_check"), None);
            // 키 묶음 동작이 없는 항목에는 달지 않는다
            assert_eq!(accel_of(&km, "secure_input"), None);
            assert_eq!(accel_of(&km, "settings_file"), None);
        }

        #[test]
        fn user_binding_changes_the_menu_shortcut() {
            // 같은 동작에 묶음이 여럿이면 가장 나중에 정한 것이 이긴다
            let (km, _) = Keymap::build(&["super+shift+n=new_tab".into()]);
            assert_eq!(
                accel_of(&km, "new_tab"),
                Some(Accelerator::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyN))
            );
            // 새로 묶은 동작도 달린다
            let (km, _) = Keymap::build(&["super+u=check_for_updates".into()]);
            assert_eq!(
                accel_of(&km, "update_check"),
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyU))
            );
        }

        #[test]
        fn later_binding_that_cannot_be_on_the_menu_falls_back_to_an_earlier_one() {
            // Ctrl 묶음이 가장 나중이어도 메뉴에는 Cmd 묶음을 단다(Ctrl 묶음은 창의 키 처리가 그대로 받는다)
            let (km, _) = Keymap::build(&["ctrl+t=new_tab".into()]);
            assert_eq!(
                accel_of(&km, "new_tab"),
                Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyT))
            );
        }

        #[test]
        fn unbind_and_clear_remove_the_menu_shortcut() {
            let (km, _) = Keymap::build(&["super+comma=unbind".into()]);
            assert_eq!(accel_of(&km, "settings"), None);
            assert!(accel_of(&km, "new_tab").is_some());
            let (km, _) = Keymap::build(&["clear".into()]);
            assert!(accelerators(&km).is_empty());
        }

        #[test]
        fn bindings_the_menu_cannot_stand_in_for_get_no_shortcut() {
            // 메뉴가 대신하면 달라지는 묶음: 동작할 때만 먹는 것, 키도 프로그램에 보내는 것, 모든 칸에 거는 것, 동작이 이어진 것
            for line in [
                "performable:super+u=new_tab",
                "unconsumed:super+u=new_tab",
                "all:super+u=new_tab",
            ] {
                let (km, _) = Keymap::build(&["clear".into(), line.into()]);
                assert_eq!(accel_of(&km, "new_tab"), None, "{line}");
            }
            let (km, _) = Keymap::build(&["clear".into(), "super+u=new_tab".into(), "chain=new_window".into()]);
            assert_eq!(accel_of(&km, "new_tab"), None);
            // 키 순서의 앞 키
            let (km, _) = Keymap::build(&["clear".into(), "super+a>n=new_tab".into()]);
            assert_eq!(accel_of(&km, "new_tab"), None);
            // 전역 단축키
            let (km, _) = Keymap::build(&["clear".into(), "global:super+u=new_tab".into()]);
            assert_eq!(accel_of(&km, "new_tab"), None);
        }

        #[test]
        fn every_menu_shortcut_item_has_a_keymap_action() {
            for id in ACCEL_IDS {
                assert!(accel_action(id).is_some(), "{id}");
            }
        }
    }
}
