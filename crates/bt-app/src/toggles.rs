//! 토글·설정 동작(#209): `toggle_background_opacity`, `toggle_mouse_reporting`, `set_window_theme`, `open_config`.
//! 창을 띄우지 않고 테스트하려고 판단을 순수 함수로 뺐다

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use bt_core::config::WindowTheme;

/// 지금 창이 쓸 바탕 불투명도. `opaque`는 이 창이 `toggle_background_opacity`로 불투명해졌는가
pub fn effective_opacity(config: f32, opaque: bool) -> f32 {
    if opaque { 1.0 } else { config }
}

/// 그릴 바탕 불투명도. `native_fullscreen`은 창이 macOS 네이티브 전체 화면(제 Space)인가.
/// Ghostty 1.4.0처럼 네이티브 전체 화면에서는 투명도를 끈다: 전체 화면 Space의 바탕이 회색이라 글자 뒤로 비치고
/// 뒤의 위젯이 보일 수 있다(`Config.zig` `background-opacity`, `TerminalWindow.swift` `syncAppearance`).
/// 비네이티브 전체 화면(`macos-non-native-fullscreen`)은 Ghostty처럼 투명도를 지킨다(호출하는 쪽이 `false`를 넘긴다)
pub fn drawn_opacity(config: f32, opaque: bool, native_fullscreen: bool) -> f32 {
    effective_opacity(config, opaque || native_fullscreen)
}

/// 창 바탕색: 보고 있는 칸의 지금 기본 바탕색(화면 반전·OSC 11이 든 색, #993), 그런 칸이 없으면 테마 바탕색.
/// 투명 처리·배경 그림·유리 물들임이 이 색을 쓴다(Ghostty `generic.zig`: `terminal_state.colors.background`)
pub fn window_bg(focused: Option<bt_core::Rgb>, theme: bt_core::Rgb) -> bt_core::Rgb {
    focused.unwrap_or(theme)
}

/// `toggle_background_opacity`를 할 수 있는가. `background-opacity`가 1 이상이면 창이 처음부터
/// 불투명하게 만들어지므로 하지 않는다(Ghostty 주석)
pub fn can_toggle_opacity(config: f32) -> bool {
    config < 1.0
}

/// 창이 따를 `window-theme`: 이번 실행 동안 `set_window_theme`으로 고른 것이 있으면 그것, 없으면 설정
/// (`config`를 고르면 `over`가 `None`이 되어 설정으로 돌아간다)
pub fn window_theme_mode(config: WindowTheme, over: Option<WindowTheme>) -> WindowTheme {
    over.unwrap_or(config)
}

/// 이 칸이 프로그램에 마우스를 보고하는가. `over`는 `toggle_mouse_reporting`으로 칸에 정한 값(없으면 설정을 따른다)
pub fn mouse_reporting_on(config: bool, over: Option<bool>) -> bool {
    over.unwrap_or(config)
}

/// `toggle_mouse_reporting`을 한 뒤 칸에 둘 값
pub fn toggled_mouse_reporting(config: bool, over: Option<bool>) -> Option<bool> {
    Some(!mouse_reporting_on(config, over))
}

/// 설정 파일을 열 때 어느 운영체제의 방식을 쓰는가
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenerOs {
    Macos,
    Linux,
    Windows,
}

impl OpenerOs {
    /// 지금 돌고 있는 운영체제
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            OpenerOs::Macos
        } else if cfg!(windows) {
            OpenerOs::Windows
        } else {
            OpenerOs::Linux
        }
    }
}

/// 설정 파일을 여는 명령(프로그램, 인자). 셸을 거치지 않고 인자 배열로 넘긴다.
/// macOS는 `open -t`(기본 텍스트 편집기), 리눅스는 `xdg-open`, 윈도우는 `notepad.exe`.
/// 윈도우에서 `cmd /c start`는 경로를 cmd가 다시 읽어 `&` 같은 글자로 명령이 이어질 수 있고, `explorer`는 확장자 없는 설정 파일에서
/// "무엇으로 열까요" 창을 띄우므로 쓰지 않는다(#1156)
pub fn config_open_argv(path: &Path, os: OpenerOs) -> Vec<OsString> {
    match os {
        OpenerOs::Macos => vec!["open".into(), "-t".into(), path.as_os_str().to_owned()],
        OpenerOs::Linux => vec!["xdg-open".into(), path.as_os_str().to_owned()],
        OpenerOs::Windows => vec!["notepad.exe".into(), path.as_os_str().to_owned()],
    }
}

/// 링크·파일을 열 때 무엇을 여는가(#1158)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenWhat<'a> {
    /// 주소(http·https·mailto·묻고 난 다른 스킴). `classify`가 허용 목록을 지난 것
    Url(&'a str),
    /// 기본 앱으로 여는 파일·폴더
    Path(&'a Path),
    /// 열지 않고 보이기만 한다(macOS는 Finder에서 선택, 그 밖에는 들어 있는 폴더)
    Reveal(&'a Path),
}

/// 윈도우 `explorer.exe`에 넘겨도 되는 경로로 만든다. 드라이브 절대 경로(`C:\…`, `C:/…`)만 받는다.
/// `canonicalize`가 내는 `\\?\C:\…`는 접두사를 떼고 받고, UNC(`\\서버\…`, `\\?\UNC\…`)·장치(`\\.\`)·상대 경로·제어 문자는 거절한다
/// (SMB로 붙거나 explorer 옵션으로 읽히는 것을 막는다)
fn windows_open_path(path: &Path) -> Option<OsString> {
    let s = path.to_str()?;
    let s = s.strip_prefix(r"\\?\").unwrap_or(s);
    let b = s.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    // 쉼표는 explorer가 옵션 구분자로 읽고(`a,/root,C:\\x`), 따옴표는 명령줄 인용을 깬다
    if !drive || s.chars().any(|c| c.is_control() || c == ',' || c == '"') || s[3..].starts_with(['\\', '/']) {
        return None;
    }
    Some(s.into())
}

/// 윈도우 `explorer.exe`에 넘겨도 되는 주소인가. 스킴으로 시작하는 것만 받아 `-`·`/`로 시작하는 explorer 옵션(`/select,` `/root,`)으로 읽히지 않게 한다.
/// 따옴표(명령줄 인용을 깸)·역슬래시(주소에 쓰지 않음)가 든 것도 받지 않는다. 쉼표는 넘길 때 `%2C`로 바꾼다
fn windows_open_url(url: &str) -> bool {
    let scheme_len = url
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        .count();
    url.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && scheme_len >= 2
        && url.as_bytes().get(scheme_len) == Some(&b':')
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '\\')
}

/// 링크·파일을 여는 명령(프로그램, 인자). 셸을 거치지 않고 인자 배열로 넘긴다. 열면 안 되는 대상이면 `None`.
/// macOS는 `open`, 리눅스는 `xdg-open`, 윈도우는 `explorer.exe <대상>`(주소는 기본 브라우저·메일 앱, 파일은 연결된 앱).
/// 윈도우에서 `cmd /c start`는 대상을 cmd가 다시 읽어 `&`·`^`·`%`로 명령이 이어질 수 있어 쓰지 않는다. `rundll32 url.dll,FileProtocolHandler`는
/// 문서화되지 않은 입구이고 파일이면 실행 파일도 곧바로 실행하므로 쓰지 않는다. `explorer.exe`는 일을 마쳐도 종료 코드 1을 내므로
/// 종료 코드로 성공을 판정하지 않는다(띄우는 데 성공했는지만 본다)(#1158)
pub fn open_argv(what: OpenWhat<'_>, os: OpenerOs) -> Option<Vec<OsString>> {
    match (os, what) {
        (OpenerOs::Macos, OpenWhat::Url(u)) => Some(vec!["open".into(), u.into()]),
        (OpenerOs::Macos, OpenWhat::Path(p)) => Some(vec!["open".into(), p.as_os_str().to_owned()]),
        (OpenerOs::Macos, OpenWhat::Reveal(p)) => Some(vec!["open".into(), "-R".into(), p.as_os_str().to_owned()]),
        (OpenerOs::Linux, OpenWhat::Url(u)) => Some(vec!["xdg-open".into(), u.into()]),
        (OpenerOs::Linux, OpenWhat::Path(p)) => Some(vec!["xdg-open".into(), p.as_os_str().to_owned()]),
        (OpenerOs::Linux, OpenWhat::Reveal(p)) => {
            Some(vec!["xdg-open".into(), p.parent().unwrap_or(p).as_os_str().to_owned()])
        }
        // explorer는 명령줄의 쉼표를 옵션 구분자로 읽으므로 주소의 쉼표는 `%2C`로 바꿔 넘긴다(같은 주소, 자동 보안 검토가 짚음)
        (OpenerOs::Windows, OpenWhat::Url(u)) => {
            windows_open_url(u).then(|| vec!["explorer.exe".into(), u.replace(',', "%2C").into()])
        }
        (OpenerOs::Windows, OpenWhat::Path(p)) => Some(vec!["explorer.exe".into(), windows_open_path(p)?]),
        (OpenerOs::Windows, OpenWhat::Reveal(p)) => {
            // 윈도우 경로는 어느 호스트에서도 같게 글자로 잘라 들어 있는 폴더를 얻는다(`Path::parent`는 호스트의 구분자만 안다)
            let full = windows_open_path(p)?;
            let full = full.to_str()?;
            let dir = match full.rfind(['\\', '/']) {
                Some(i) if i > 2 => &full[..i],
                Some(i) => &full[..=i],
                None => full,
            };
            Some(vec!["explorer.exe".into(), dir.into()])
        }
    }
}

/// 설정 실행 파일(SwiftUI 설정 창)의 이름. 앱 묶음의 `Contents/MacOS/`에 `kkaebi`·`btctl`과 나란히 든다(#1081)
pub const SETTINGS_BIN: &str = "kkaebi-settings";

/// "설정…"이 할 일
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsOpen {
    /// 설정 창 실행 파일을 띄운다
    Window(PathBuf),
    /// 설정 파일을 글 편집기로 연다(창이 없는 곳: Linux, 실행 파일이 없는 개발 빌드)
    File,
}

/// "설정…"(Cmd+,)이 설정 창을 띄울지 파일을 열지 정한다. macOS이고 실행 중인 `kkaebi`와 같은 폴더에
/// `kkaebi-settings`가 있을 때만 창이다. `exists`는 파일이 있는지 묻는 함수(시험에서 바꿔 끼운다)
pub fn settings_open_plan(macos: bool, exe: Option<&Path>, exists: impl Fn(&Path) -> bool) -> SettingsOpen {
    if !macos {
        return SettingsOpen::File;
    }
    match exe.and_then(Path::parent).map(|d| d.join(SETTINGS_BIN)) {
        Some(bin) if exists(&bin) => SettingsOpen::Window(bin),
        _ => SettingsOpen::File,
    }
}

/// 설정 창 프로세스에 넘길 환경 변수: 이 깨비의 제어 소켓(`BT_SOCKET`)과 실행 파일(`KKAEBI_BIN`).
/// 설정 창은 `KKAEBI_BIN +settings-schema`·`+set-config`를 부르고, 바꾼 뒤 같은 폴더의 `btctl reload-config`로 이 깨비에 알린다
pub fn settings_env(socket: Option<&Path>, exe: &Path) -> Vec<(&'static str, OsString)> {
    let mut v = Vec::new();
    if let Some(s) = socket {
        v.push((bt_core::proto::ENV_SOCKET, s.as_os_str().to_owned()));
    }
    v.push(("KKAEBI_BIN", exe.as_os_str().to_owned()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "설정…"은 macOS에서 옆에 설정 창 실행 파일이 있을 때만 창을, 아니면 파일 열기로 돌아간다(#1081)
    #[test]
    fn settings_open_plan_picks_window_only_on_macos_with_the_binary_next_to_exe() {
        let exe = Path::new("/App/Contents/MacOS/kkaebi");
        let want = PathBuf::from("/App/Contents/MacOS/kkaebi-settings");
        let has = |p: &Path| p == want;
        assert_eq!(
            settings_open_plan(true, Some(exe), has),
            SettingsOpen::Window(want.clone())
        );
        assert_eq!(settings_open_plan(true, Some(exe), |_| false), SettingsOpen::File);
        assert_eq!(settings_open_plan(true, None, |_| true), SettingsOpen::File);
        assert_eq!(settings_open_plan(false, Some(exe), |_| true), SettingsOpen::File);
    }

    #[test]
    fn settings_env_carries_socket_and_exe() {
        let env = settings_env(Some(Path::new("/run/s.sock")), Path::new("/App/kkaebi"));
        assert_eq!(env[0], (bt_core::proto::ENV_SOCKET, OsString::from("/run/s.sock")));
        assert_eq!(env[1], ("KKAEBI_BIN", OsString::from("/App/kkaebi")));
        let none = settings_env(None, Path::new("/App/kkaebi"));
        assert_eq!(none.len(), 1);
    }

    /// 창 바탕색은 보고 있는 칸의 지금 기본 바탕색을 따른다(#993): OSC 11로 바꾼 색에도 투명도가 걸리고 유리가 그 색으로 물든다
    #[test]
    fn window_bg_follows_the_focused_panes_current_background() {
        let (theme, osc) = (
            bt_core::Rgb { r: 40, g: 44, b: 52 },
            bt_core::Rgb { r: 160, g: 32, b: 32 },
        );
        assert_eq!(window_bg(Some(osc), theme), osc);
        assert_eq!(window_bg(Some(theme), theme), theme);
        assert_eq!(window_bg(None, theme), theme);
    }

    /// 두 그리기 길 모두 창 바탕색을 같은 함수로 정하고, 칸마다 자기 바탕색을 투명 색으로 건다(#993)
    #[test]
    fn both_draw_paths_use_the_panes_own_background_for_see_through() {
        let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        for (name, src, canvas) in [
            ("CPU", include_str!("app.rs"), "canvas"),
            ("GPU", include_str!("app/gpu_frame.rs"), "lower"),
        ] {
            let src = squash(src);
            assert!(
                src.contains(&squash("let win_bg = crate::toggles::window_bg(views.iter().find(|v| v.focused).map(|v| v.screen.background)")),
                "{name}: 창 바탕색"
            );
            assert!(
                src.contains(&squash(&format!(
                    "{canvas}.set_see_through(screen.background, (opacity * 255.0).round() as u8);"
                ))),
                "{name}: 칸의 바탕색"
            );
        }
    }
    use crate::keymap::{Action, parse_action};

    /// 네이티브 전체 화면이면 불투명으로 그리고, 나오면 설정값으로 돌아온다(#921, Ghostty `syncAppearance`)
    #[test]
    fn native_fullscreen_draws_opaque_like_ghostty() {
        assert_eq!(drawn_opacity(0.7, false, true), 1.0);
        assert_eq!(drawn_opacity(0.0, false, true), 1.0);
        assert_eq!(drawn_opacity(0.7, false, false), 0.7, "전체 화면이 아니면 설정값");
        assert_eq!(drawn_opacity(0.7, true, false), 1.0, "토글로 불투명이면 1");
        assert_eq!(drawn_opacity(1.0, false, true), 1.0);
    }

    #[test]
    fn opacity_toggle_switches_between_config_and_opaque() {
        assert_eq!(effective_opacity(0.8, false), 0.8);
        assert_eq!(effective_opacity(0.8, true), 1.0);
        assert_eq!(effective_opacity(0.0, true), 1.0);
    }

    #[test]
    fn opacity_toggle_does_nothing_when_config_is_opaque() {
        assert!(can_toggle_opacity(0.99));
        assert!(!can_toggle_opacity(1.0));
        assert!(!can_toggle_opacity(1.5));
    }

    #[test]
    fn window_theme_override_survives_and_config_returns() {
        // 고른 것이 없으면 설정을 따른다(설정을 다시 읽어 window-theme이 바뀌어도 따라간다)
        assert_eq!(window_theme_mode(WindowTheme::Dark, None), WindowTheme::Dark);
        // 고른 것이 있으면 설정이 무엇이든 그것이 이긴다
        assert_eq!(
            window_theme_mode(WindowTheme::Dark, Some(WindowTheme::Light)),
            WindowTheme::Light
        );
        assert_eq!(
            window_theme_mode(WindowTheme::Auto, Some(WindowTheme::System)),
            WindowTheme::System
        );
    }

    #[test]
    fn mouse_reporting_toggle_flips_the_effective_value() {
        assert!(mouse_reporting_on(true, None));
        assert!(!mouse_reporting_on(true, Some(false)));
        assert!(mouse_reporting_on(false, Some(true)));
        // 설정이 켬이면 첫 토글은 끔, 한 번 더 하면 켬
        let once = toggled_mouse_reporting(true, None);
        assert_eq!(once, Some(false));
        assert_eq!(toggled_mouse_reporting(true, once), Some(true));
        // 설정이 끔이면 첫 토글은 켬
        assert_eq!(toggled_mouse_reporting(false, None), Some(true));
    }

    #[test]
    fn config_is_opened_with_an_argument_array() {
        let p = Path::new("/tmp/b term; rm -rf x/config");
        let mac = config_open_argv(p, OpenerOs::Macos);
        assert_eq!(mac, vec![OsString::from("open"), "-t".into(), p.as_os_str().to_owned()]);
        let linux = config_open_argv(p, OpenerOs::Linux);
        assert_eq!(linux, vec![OsString::from("xdg-open"), p.as_os_str().to_owned()]);
        // 윈도우: cmd /c start는 경로를 cmd가 다시 읽어 &·^ 같은 글자로 명령이 이어질 수 있어 쓰지 않는다. 경로는 한 인자 그대로
        let win = Path::new(r"C:\Users\a b&calc\kkaebi\config");
        let w = config_open_argv(win, OpenerOs::Windows);
        assert_eq!(w, vec![OsString::from("notepad.exe"), win.as_os_str().to_owned()]);
    }

    #[test]
    fn links_and_files_are_opened_with_an_argument_array_per_os() {
        let url = "https://example.com/a b&c%20d?x=1&y=^z#한글";
        let url = &url.replace(' ', "%20");
        let u = |os| open_argv(OpenWhat::Url(url), os).unwrap();
        assert_eq!(u(OpenerOs::Macos), vec![OsString::from("open"), url.into()]);
        assert_eq!(u(OpenerOs::Linux), vec![OsString::from("xdg-open"), url.into()]);
        assert_eq!(u(OpenerOs::Windows), vec![OsString::from("explorer.exe"), url.into()]);
        let win = Path::new(r"C:\Users\한 글&calc %PATH%\문서 a^b.txt");
        let w = open_argv(OpenWhat::Path(win), OpenerOs::Windows).unwrap();
        assert_eq!(w, vec![OsString::from("explorer.exe"), win.as_os_str().to_owned()]);
        let unix = Path::new("/tmp/한 글&x %y/a b.txt");
        assert_eq!(
            open_argv(OpenWhat::Path(unix), OpenerOs::Macos).unwrap(),
            vec![OsString::from("open"), unix.as_os_str().to_owned()]
        );
        assert_eq!(
            open_argv(OpenWhat::Reveal(unix), OpenerOs::Macos).unwrap(),
            vec![OsString::from("open"), "-R".into(), unix.as_os_str().to_owned()]
        );
        assert_eq!(
            open_argv(OpenWhat::Reveal(unix), OpenerOs::Linux).unwrap(),
            vec![
                OsString::from("xdg-open"),
                Path::new("/tmp/한 글&x %y").as_os_str().to_owned()
            ]
        );
        // 윈도우의 보이기는 explorer 옵션(/select,)을 쓰지 않고 들어 있는 폴더를 연다
        let r = open_argv(OpenWhat::Reveal(win), OpenerOs::Windows).unwrap();
        assert_eq!(
            r,
            vec![
                OsString::from("explorer.exe"),
                OsString::from(r"C:\Users\한 글&calc %PATH%")
            ]
        );
    }

    #[test]
    fn windows_open_never_lets_a_target_become_an_explorer_option() {
        // explorer.exe는 명령줄의 쉼표를 옵션 구분자로 읽는다. 주소의 쉼표는 `%2C`로 바꿔 넘기고(같은 주소),
        // 따옴표·역슬래시가 든 주소와 쉼표·따옴표가 든 경로는 넘기지 않는다(자동 보안 검토가 짚음)
        let argv = open_argv(OpenWhat::Url("https://a/x,/root,C:\\y"), OpenerOs::Windows);
        assert_eq!(argv, None, "역슬래시가 든 주소");
        let argv = open_argv(
            OpenWhat::Url("https://maps.example/@37.5,127.0,/select,x"),
            OpenerOs::Windows,
        )
        .unwrap();
        assert_eq!(
            argv,
            vec![
                OsString::from("explorer.exe"),
                "https://maps.example/@37.5%2C127.0%2C/select%2Cx".into()
            ]
        );
        assert_eq!(open_argv(OpenWhat::Url("https://a/\"x"), OpenerOs::Windows), None);
        for bad in [r"C:\a,b\x.txt", r"C:\a\x,/root,C:\y.txt", "C:\\a\"b.txt"] {
            assert_eq!(
                open_argv(OpenWhat::Path(Path::new(bad)), OpenerOs::Windows),
                None,
                "{bad:?}"
            );
            assert_eq!(
                open_argv(OpenWhat::Reveal(Path::new(bad)), OpenerOs::Windows),
                None,
                "{bad:?}"
            );
        }
        for bad in [
            "/select,C:\\x",
            "/root,C:\\x",
            "-x",
            "--help",
            " https://a/",
            "https://a/ b",
            "https://a/\n",
            "",
            "x",
            ":",
            "1http://a",
        ] {
            assert_eq!(open_argv(OpenWhat::Url(bad), OpenerOs::Windows), None, "{bad:?}");
        }
        for bad in [
            "/select,C:\\x",
            "-x",
            "relative\\x.txt",
            "C:x.txt",
            r"\\server\share\x.txt",
            r"\\?\UNC\server\share\x.txt",
            r"\\.\pipe\p",
            "//server/share/x",
            r"C:\\server\x",
            "C:\\x\ny",
            "",
        ] {
            let p = Path::new(bad);
            assert_eq!(open_argv(OpenWhat::Path(p), OpenerOs::Windows), None, "{bad:?}");
            assert_eq!(open_argv(OpenWhat::Reveal(p), OpenerOs::Windows), None, "{bad:?}");
        }
        // canonicalize가 내는 verbatim 드라이브 경로는 접두사를 떼고 받는다
        let v = open_argv(OpenWhat::Path(Path::new(r"\\?\C:\Users\a b\x.txt")), OpenerOs::Windows).unwrap();
        assert_eq!(
            v,
            vec![OsString::from("explorer.exe"), OsString::from(r"C:\Users\a b\x.txt")]
        );
        // 허용하는 주소
        for ok in ["https://a/", "http://a/?x=1&y=2", "mailto:a@b.c", "ssh://h"] {
            assert!(open_argv(OpenWhat::Url(ok), OpenerOs::Windows).is_some(), "{ok}");
        }
    }

    #[test]
    fn parses_the_toggle_actions() {
        assert_eq!(
            parse_action("toggle_background_opacity"),
            Ok(Some(Action::ToggleBackgroundOpacity))
        );
        assert_eq!(
            parse_action("toggle_mouse_reporting"),
            Ok(Some(Action::ToggleMouseReporting))
        );
        assert_eq!(parse_action("toggle_readonly"), Ok(Some(Action::ToggleReadonly)));
        assert_eq!(parse_action("open_config"), Ok(Some(Action::OpenConfig)));
        // 기본값 os_open과 Ghostty에 있는 값 new_window(GTK 전용)를 받는다
        assert_eq!(parse_action("open_config:os_open"), Ok(Some(Action::OpenConfig)));
        assert_eq!(parse_action("open_config:new_window"), Ok(Some(Action::OpenConfig)));
        assert!(parse_action("open_config:vim").is_err());
    }

    #[test]
    fn parses_set_window_theme() {
        assert_eq!(
            parse_action("set_window_theme:config"),
            Ok(Some(Action::SetWindowTheme(None)))
        );
        assert_eq!(
            parse_action("set_window_theme:system"),
            Ok(Some(Action::SetWindowTheme(Some(WindowTheme::System))))
        );
        assert_eq!(
            parse_action("set_window_theme:light"),
            Ok(Some(Action::SetWindowTheme(Some(WindowTheme::Light))))
        );
        assert_eq!(
            parse_action("set_window_theme:dark"),
            Ok(Some(Action::SetWindowTheme(Some(WindowTheme::Dark))))
        );
        // 인자가 없거나 모르는 값, 설정의 window-theme 값(auto·ghostty)은 동작의 값이 아니다
        assert!(parse_action("set_window_theme").is_err());
        assert!(parse_action("set_window_theme:auto").is_err());
        assert!(parse_action("set_window_theme:ghostty").is_err());
    }
}
