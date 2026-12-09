//! 셸 통합을 탭의 셸에 싣는다(#43). 스크립트는 실행 파일에 묶여 있다가 사용자 전용 폴더에 풀린다

use std::path::{Path, PathBuf};

use bt_core::config::ShellFeatures;
use bt_term::SpawnOptions;

const FILES: &[(&str, &str)] = &[
    (
        "zsh/.zshenv",
        include_str!("../../../assets/shell-integration/zsh/.zshenv"),
    ),
    (
        "zsh/kkaebi.zsh",
        include_str!("../../../assets/shell-integration/zsh/kkaebi.zsh"),
    ),
    ("bash/rc", include_str!("../../../assets/shell-integration/bash/rc")),
    // fish·nushell·elvish는 XDG_DATA_DIRS 아래에서 찾는 이름 그대로 둔다(fish/vendor_conf.d, nushell/vendor/autoload, elvish/lib)
    (
        "fish/vendor_conf.d/kkaebi-shell-integration.fish",
        include_str!("../../../assets/shell-integration/fish/vendor_conf.d/kkaebi-shell-integration.fish"),
    ),
    (
        "nushell/vendor/autoload/kkaebi.nu",
        include_str!("../../../assets/shell-integration/nushell/vendor/autoload/kkaebi.nu"),
    ),
    (
        "elvish/lib/kkaebi-integration.elv",
        include_str!("../../../assets/shell-integration/elvish/lib/kkaebi-integration.elv"),
    ),
    (
        "bash/kkaebi.bash",
        include_str!("../../../assets/shell-integration/bash/kkaebi.bash"),
    ),
    // PowerShell(#1151)은 `-Command`로 이 스크립트의 글을 읽힌다
    (
        "powershell/kkaebi.ps1",
        include_str!("../../../assets/shell-integration/powershell/kkaebi.ps1"),
    ),
];

/// 셸 종류
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Zsh,
    Bash,
    Fish,
    Nushell,
    Elvish,
    /// PowerShell 5.1(`powershell.exe`)과 7+(`pwsh`). 윈도우·유닉스 모두(#1151)
    Powershell,
}

impl Shell {
    /// 프로그램 이름으로 셸을 안다. 경로 구분자는 `/`와 `\` 둘 다 보고(윈도우 경로를 유닉스에서도 읽는다),
    /// 대소문자와 `.exe`는 가리지 않는다
    pub fn detect(program: &str) -> Option<Self> {
        let base = program
            .rsplit(['/', '\\'])
            .next()?
            .trim_start_matches('-')
            .to_ascii_lowercase();
        match base.strip_suffix(".exe").unwrap_or(&base) {
            "zsh" => Some(Shell::Zsh),
            "bash" => Some(Shell::Bash),
            "fish" => Some(Shell::Fish),
            "nu" => Some(Shell::Nushell),
            "elvish" => Some(Shell::Elvish),
            "pwsh" | "powershell" => Some(Shell::Powershell),
            _ => None,
        }
    }
}

/// PowerShell을 띄울 인자. 사용자의 프로필은 읽히고(`-NoProfile`을 주지 않는다), 그 뒤에 스크립트 글을 스크립트 블록으로 만들어 읽힌다.
/// 파일을 점으로 읽으면 실행 정책이 Restricted인 윈도우 PC에서 막히지만 스크립트 블록은 정책 대상이 아니다.
/// 폴더는 환경 변수 `BT_SHELL_INTEGRATION_DIR`에서 읽어 따옴표·이스케이프 문제를 만들지 않는다
pub fn powershell_args() -> Vec<String> {
    vec![
        "-NoLogo".into(),
        "-NoExit".into(),
        "-Command".into(),
        ". ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:BT_SHELL_INTEGRATION_DIR 'powershell/kkaebi.ps1'))))".into(),
    ]
}

/// `shell-integration = powershell`로 띄울 PowerShell 프로그램. 지금 셸이 이미 PowerShell이면 그것, 아니면 PATH에서
/// `pwsh`(7+)를 먼저, 없으면 `powershell`(5.1)을 찾는다. `ext`는 실행 파일 확장자(윈도우 `.exe`, 유닉스는 빈 글)
pub fn powershell_program(
    current: &str,
    path_var: Option<&std::ffi::OsStr>,
    ext: &str,
    is_file: impl Fn(&Path) -> bool,
) -> Option<String> {
    if Shell::detect(current) == Some(Shell::Powershell) {
        return Some(current.to_string());
    }
    let dirs: Vec<PathBuf> = std::env::split_paths(path_var?).filter(|d| d.is_absolute()).collect();
    ["pwsh", "powershell"].iter().find_map(|name| {
        dirs.iter()
            .map(|d| d.join(format!("{name}{ext}")))
            .find(|p| is_file(p))
            .map(|p| p.to_string_lossy().into_owned())
    })
}

/// 스크립트를 사용자 전용 폴더(제어 소켓과 같은 0700 폴더 아래)에 풀고 그 폴더를 돌려준다. 앱이 뜰 때마다 다시 쓴다
pub fn install() -> std::io::Result<PathBuf> {
    let uid = crate::control::uid();
    let base = bt_core::proto::socket_dir(uid);
    crate::control::prepare_dir(&base, uid)?;
    let dir = base.join("shell-integration").join(env!("CARGO_PKG_VERSION"));
    for (rel, text) in FILES {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
    }
    Ok(dir)
}

/// Kkaebi 실행 파일이 있는 폴더. `btctl`이 함께 있고, PATH 구분자(`:`)나 제어 문자가 없는
/// 절대 경로일 때만 쓴다(`path` 기능이 PATH에 더할 폴더)
pub fn bin_dir_of(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let text = dir.to_str()?;
    if !dir.is_absolute() || text.chars().any(|c| c == ':' || c.is_control()) {
        return None;
    }
    dir.join("btctl").is_file().then(|| dir.to_path_buf())
}

/// 셸이 `XDG_DATA_DIRS`에서 읽는 값: 우리 폴더를 맨 앞에 두고 원래 목록을 그대로 잇는다(Ghostty `setupXdgDataDirs`).
/// 변수가 없으면 XDG 규격의 기본값을 함께 둬 기본 폴더를 잃지 않게 한다. 절대 경로가 아니거나 `:`·제어 문자가 든 폴더는
/// 목록을 깨므로 쓰지 않는다(`None`)
pub fn xdg_data_dirs_with(existing: Option<&str>, dir: &Path) -> Option<String> {
    let text = dir.to_str()?;
    if !dir.is_absolute() || text.chars().any(|c| c == ':' || c.is_control()) {
        return None;
    }
    Some(match existing.unwrap_or("/usr/local/share:/usr/share") {
        "" => text.to_string(),
        cur => format!("{text}:{cur}"),
    })
}

/// 기본 셸을 띄우는 탭에 셸 통합을 싣는다. `mode`는 설정 shell-integration(detect·none·zsh·bash·fish·nushell·elvish)
pub fn apply(opts: &mut SpawnOptions, dir: &Path, mode: &str, features: &ShellFeatures, bin_dir: Option<&Path>) {
    let path_var = std::env::var_os("PATH");
    apply_in(
        opts,
        dir,
        mode,
        features,
        bin_dir,
        &bt_term::login_shell::default_shell(),
        path_var.as_deref(),
    )
}

/// `apply`의 본체. 셸 경로와 PATH를 받아 시험이 환경을 건드리지 않게 한다
fn apply_in(
    opts: &mut SpawnOptions,
    dir: &Path,
    mode: &str,
    features: &ShellFeatures,
    bin_dir: Option<&Path>,
    shell_path: &str,
    path_var: Option<&std::ffi::OsStr>,
) {
    if opts.program.is_some() || mode == "none" {
        return;
    }
    let shell_path = shell_path.to_string();
    let shell = match mode {
        "powershell" => Some(Shell::Powershell),
        "zsh" => Some(Shell::Zsh),
        "bash" => Some(Shell::Bash),
        "fish" => Some(Shell::Fish),
        "nushell" => Some(Shell::Nushell),
        "elvish" => Some(Shell::Elvish),
        _ => Shell::detect(&shell_path),
    };
    let Some(shell) = shell else { return };
    // PowerShell은 셸 프로그램을 고른다(지금 셸이 아니면 PATH에서 찾는다). 못 찾으면 아무것도 싣지 않는다
    let pwsh = if shell == Shell::Powershell {
        let ext = if cfg!(windows) { ".exe" } else { "" };
        match powershell_program(&shell_path, path_var, ext, |p| p.is_file()) {
            Some(p) => Some(p),
            None => return,
        }
    } else {
        None
    };
    // fish·nushell·elvish는 환경 변수 하나(XDG_DATA_DIRS)로만 싣는다. 폴더가 목록을 깨면 아무것도 싣지 않는다
    let xdg = match shell {
        Shell::Fish | Shell::Nushell | Shell::Elvish => {
            match xdg_data_dirs_with(std::env::var("XDG_DATA_DIRS").ok().as_deref(), dir) {
                Some(v) => Some(v),
                None => return,
            }
        }
        _ => None,
    };
    opts.env
        .push(("BT_SHELL_INTEGRATION_DIR".into(), dir.to_string_lossy().into_owned()));
    // 스크립트는 이 목록의 이름과 정확히 맞는 것만 켠다(eval하지 않는다). 비어 있어도 싣는다
    opts.env.push(("BT_SHELL_FEATURES".into(), features.to_list()));
    if let Some(b) = bin_dir {
        opts.env.push(("BT_BIN_DIR".into(), b.to_string_lossy().into_owned()));
    }
    match shell {
        Shell::Zsh => {
            if let Ok(orig) = std::env::var("ZDOTDIR") {
                opts.env.push(("BT_ORIG_ZDOTDIR".into(), orig));
            }
            opts.env
                .push(("ZDOTDIR".into(), dir.join("zsh").to_string_lossy().into_owned()));
            // 셸은 그대로 로그인 셸로(SpawnOptions 기본)
        }
        Shell::Bash => {
            opts.program = Some(shell_path);
            opts.args = vec![
                "--rcfile".into(),
                dir.join("bash/rc").to_string_lossy().into_owned(),
                "-i".into(),
            ];
            opts.env.push(("BT_BASH_LOGIN".into(), "1".into()));
        }
        Shell::Powershell => {
            opts.program = pwsh;
            opts.args = powershell_args();
        }
        Shell::Fish | Shell::Nushell | Shell::Elvish => {
            // 셸이 시작할 때 XDG_DATA_DIRS 아래의 스크립트를 읽는다. 스크립트가 처음에 이 변수에서 우리 폴더를 빼 하위 프로세스에 새지 않게 한다
            opts.env.push((
                "BT_SHELL_INTEGRATION_XDG_DIR".into(),
                dir.to_string_lossy().into_owned(),
            ));
            opts.env.push(("XDG_DATA_DIRS".into(), xdg.unwrap_or_default()));
        }
    }
}

// 셸 통합(SHELL·XDG_DATA_DIRS)은 윈도우에 아직 없어 유닉스에서만 돈다(#1145)
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn detects_shells_by_name() {
        assert_eq!(Shell::detect("/bin/zsh"), Some(Shell::Zsh));
        assert_eq!(Shell::detect("-zsh"), Some(Shell::Zsh));
        assert_eq!(Shell::detect("/opt/homebrew/bin/bash"), Some(Shell::Bash));
        assert_eq!(Shell::detect("/usr/bin/tcsh"), None);
    }

    #[test]
    fn explicit_programs_are_left_alone() {
        let mut o = SpawnOptions {
            program: Some("htop".into()),
            ..Default::default()
        };
        apply(&mut o, Path::new("/x"), "detect", &ShellFeatures::default(), None);
        assert!(o.env.is_empty());
        let mut o = SpawnOptions::default();
        apply(&mut o, Path::new("/x"), "none", &ShellFeatures::default(), None);
        assert!(o.env.is_empty());
        let mut o = SpawnOptions::default();
        apply(&mut o, Path::new("/x"), "bash", &ShellFeatures::default(), None);
        assert_eq!(o.args[0], "--rcfile");
        assert!(o.env.iter().any(|(k, _)| k == "BT_BASH_LOGIN"));
    }

    fn env_of<'a>(o: &'a SpawnOptions, key: &str) -> Option<&'a str> {
        o.env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    #[test]
    fn features_and_bin_dir_go_to_the_shell_as_env() {
        let f = ShellFeatures {
            cursor: false,
            ..ShellFeatures::default()
        };
        let mut o = SpawnOptions::default();
        apply(&mut o, Path::new("/x"), "zsh", &f, Some(Path::new("/opt/bt")));
        assert_eq!(env_of(&o, "BT_SHELL_FEATURES"), Some("title,path"));
        assert_eq!(env_of(&o, "BT_BIN_DIR"), Some("/opt/bt"));
        // 폴더를 못 찾았으면 BT_BIN_DIR은 싣지 않는다
        let mut o = SpawnOptions::default();
        apply(&mut o, Path::new("/x"), "zsh", &f, None);
        assert_eq!(env_of(&o, "BT_BIN_DIR"), None);
        // 모두 꺼도 변수는 싣는다(비어 있음): 셸이 기본값으로 켜지 않게
        let mut o = SpawnOptions::default();
        let mut none = ShellFeatures::default();
        none.apply("false");
        apply(&mut o, Path::new("/x"), "zsh", &none, None);
        assert_eq!(env_of(&o, "BT_SHELL_FEATURES"), Some(""));
    }

    #[test]
    fn bin_dir_needs_btctl_and_a_plain_path() {
        let base = std::env::temp_dir().join(format!("bt-bindir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let exe = base.join("kkaebi");
        assert_eq!(bin_dir_of(&exe), None, "btctl이 없으면 더하지 않는다");
        std::fs::write(base.join("btctl"), "").unwrap();
        assert_eq!(bin_dir_of(&exe).as_deref(), Some(base.as_path()));
        // PATH 구분자(:)가 든 폴더는 PATH에 더하지 않는다
        let odd = base.join("a:b");
        std::fs::create_dir_all(&odd).unwrap();
        std::fs::write(odd.join("btctl"), "").unwrap();
        assert_eq!(bin_dir_of(&odd.join("kkaebi")), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    // ---- 스크립트 테스트: zsh -f / bash --norc로 스크립트를 읽어 나온 바이트를 본다 ----
    // 사용자의 .zshrc·.bashrc를 읽지 않고(환경도 비운다), 그 셸이 없으면 건너뛴다

    /// 시험이 쓸 bash. `BT_TEST_BASH`(절대 경로)로 고른다(#1025). 자식에게 `PATH=/usr/bin:/bin`을 주므로
    /// 이름만 쓰면 부모의 PATH와 상관없이 늘 그 PATH의 bash(macOS는 3.2)를 띄운다
    fn bash_prog() -> String {
        std::env::var("BT_TEST_BASH")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "bash".into())
    }

    fn have(sh: &str) -> bool {
        std::process::Command::new(sh)
            .arg("-c")
            .arg("exit 0")
            .env("PATH", "/usr/bin:/bin")
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// 스크립트를 읽고 `body`를 돌린 표준 출력
    fn run_script(shell: Shell, features: Option<&str>, bin_dir: Option<&str>, body: &str) -> String {
        run_script_in(shell, features, bin_dir, None, body)
    }

    /// `run_script`를 `cwd` 폴더에서 돌린다
    fn run_script_in(
        shell: Shell,
        features: Option<&str>,
        bin_dir: Option<&str>,
        cwd: Option<&Path>,
        body: &str,
    ) -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/shell-integration");
        let bash = bash_prog();
        let (prog, args, script): (&str, &[&str], &str) = match shell {
            Shell::Zsh => ("zsh", &["-f", "-c"], "zsh/kkaebi.zsh"),
            _ => (&bash, &["--norc", "--noprofile", "-c"], "bash/kkaebi.bash"),
        };
        let code = format!(". '{}'\n{body}", root.join(script).canonicalize().unwrap().display());
        let mut cmd = std::process::Command::new(prog);
        cmd.args(args)
            .arg(code)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", "/nonexistent");
        if let Some(d) = cwd {
            cmd.current_dir(d);
        }
        if let Some(f) = features {
            cmd.env("BT_SHELL_FEATURES", f);
        }
        if let Some(b) = bin_dir {
            cmd.env("BT_BIN_DIR", b);
        }
        let out = cmd.output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        // 셸이 실패하거나 아무것도 찍지 않으면 원인(종료 상태·stderr)을 남긴다. 전체 시험 중 한 번 bash 출력이 빈 채로
        // 실패했는데 원인이 남지 않았다(#642)
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "{shell:?}가 실패로 끝났다: {:?}\nstderr: {stderr}\nstdout: {stdout:?}",
            out.status
        );
        if stdout.is_empty() {
            eprintln!(
                "{shell:?}: stdout이 비었다. 종료 상태 {:?}, stderr: {stderr}",
                out.status
            );
        }
        stdout
    }

    // zsh는 훅 함수를 직접 부르고, bash는 DEBUG 덫이 명령 앞에서 preexec를 부르게 `: 글`을 실행한다
    fn prompt_then_command(shell: Shell) -> &'static str {
        match shell {
            Shell::Zsh => "_bt_precmd; _bt_precmd_prompt; _bt_preexec 'ls -l'",
            _ => "_bt_precmd; : ls -l",
        }
    }

    fn each_shell(f: impl Fn(Shell)) {
        let bash = bash_prog();
        for (sh, name) in [(Shell::Zsh, "zsh"), (Shell::Bash, bash.as_str())] {
            if have(name) {
                f(sh);
            } else {
                eprintln!("{name}이 없어 건너뜁니다");
            }
        }
    }

    #[test]
    fn cursor_feature_bar_at_prompt_and_reset_while_running() {
        each_shell(|sh| {
            let out = run_script(sh, Some("cursor"), None, prompt_then_command(sh));
            let at_prompt = out
                .find("\x1b[5 q")
                .unwrap_or_else(|| panic!("{sh:?} 막대 없음: {out:?}"));
            let running = out
                .find("\x1b[0 q")
                .unwrap_or_else(|| panic!("{sh:?} 되돌림 없음: {out:?}"));
            assert!(
                at_prompt < running,
                "{sh:?}: 프롬프트에서 막대, 그 뒤 명령이 돌 때 원래대로: {out:?}"
            );
            for off in [Some("title,path"), Some(""), None] {
                let out = run_script(sh, off, None, prompt_then_command(sh));
                assert!(
                    !out.contains(" q"),
                    "{sh:?} {off:?}: 커서 기능이 꺼졌는데 DECSCUSR가 나옴: {out:?}"
                );
            }
        });
    }

    #[test]
    fn title_feature_sets_dir_at_prompt_and_command_while_running() {
        each_shell(|sh| {
            let out = run_script(sh, Some("title"), None, prompt_then_command(sh));
            assert!(out.contains("\x1b]2;"), "{sh:?}: {out:?}");
            assert!(
                out.contains("\x1b]2;ls -l\x07") || out.contains("\x1b]2;: ls -l\x07"),
                "{sh:?}: {out:?}"
            );
            for off in [Some("cursor,path"), Some(""), None] {
                let out = run_script(sh, off, None, prompt_then_command(sh));
                assert!(
                    !out.contains("\x1b]2;"),
                    "{sh:?} {off:?}: 제목 기능이 꺼졌는데 제목이 나옴: {out:?}"
                );
            }
            // 명령 글에 든 제어 문자는 공백으로: 제목 OSC를 끊고 다른 OSC를 끼우지 못한다
            let body = match sh {
                Shell::Zsh => "_bt_precmd; _bt_precmd_prompt; _bt_preexec $'x\\e]0;evil\\a\\ey'",
                _ => "_bt_precmd; : $'x\\e]0;evil\\ay'",
            };
            let out = run_script(sh, Some("title"), None, body);
            assert!(!out.contains("\x1b]0;"), "{sh:?}: {out:?}");
            assert!(!out.contains("\x1by"), "{sh:?}: {out:?}");
        });
    }

    #[test]
    fn path_feature_appends_bin_dir_once() {
        each_shell(|sh| {
            let show = "printf '\\nPATH=%s\\n' \"$PATH\"";
            let out = run_script(
                sh,
                Some("path"),
                Some("/opt/bt/bin"),
                &format!("_bt_precmd; _bt_precmd; {show}"),
            );
            assert!(out.contains("\nPATH=/usr/bin:/bin:/opt/bt/bin\n"), "{sh:?}: {out:?}");
            let out = run_script(
                sh,
                Some("cursor,title"),
                Some("/opt/bt/bin"),
                &format!("_bt_precmd; {show}"),
            );
            assert!(out.contains("\nPATH=/usr/bin:/bin\n"), "{sh:?}: 꺼졌는데 더함: {out:?}");
            // 이미 있으면 다시 더하지 않는다
            let body = format!("PATH=/opt/bt/bin:$PATH; _bt_precmd; {show}");
            let out = run_script(sh, Some("path"), Some("/opt/bt/bin"), &body);
            assert!(out.contains("\nPATH=/opt/bt/bin:/usr/bin:/bin\n"), "{sh:?}: {out:?}");
            // 폴더 값에 PATH 구분자가 있으면 더하지 않는다
            let out = run_script(sh, Some("path"), Some("/a:/b"), &format!("_bt_precmd; {show}"));
            assert!(out.contains("\nPATH=/usr/bin:/bin\n"), "{sh:?}: {out:?}");
        });
    }

    #[test]
    fn feature_list_is_never_evaluated() {
        each_shell(|sh| {
            let marker = std::env::temp_dir().join(format!("bt-eval-{}-{sh:?}", std::process::id()));
            let _ = std::fs::remove_file(&marker);
            let m = marker.display();
            let evil = format!("cursor;touch {m};title$(touch {m})`touch {m}`");
            let out = run_script(sh, Some(&evil), None, prompt_then_command(sh));
            assert!(!marker.exists(), "{sh:?}: 기능 목록이 실행됨");
            assert!(
                !out.contains(" q") && !out.contains("\x1b]2;"),
                "{sh:?}: 정확히 맞는 이름만 켠다: {out:?}"
            );
            let _ = std::fs::remove_file(&marker);
        });
    }

    #[test]
    fn command_marks_are_still_sent_without_features() {
        each_shell(|sh| {
            let out = run_script(sh, Some(""), None, prompt_then_command(sh));
            // bash는 줄 편집기가 마지막 줄만 다시 그리므로 redraw=last를 알린다(Ghostty ghostty.bash 188줄, #329). 둘 다 cl=line으로
            // 줄 안 클릭 이동을 받는다고 밝힌다(#338). zsh는 A를 PS1 안에 넣으므로 표준 출력에는 나오지 않는다(아래 시험)
            if matches!(sh, Shell::Bash) {
                assert!(out.contains("\x1b]133;A;redraw=last;cl=line\x07"), "{sh:?}: {out:?}");
            }
            assert!(out.contains("\x1b]133;C\x07"), "{sh:?}: {out:?}");
            assert!(out.contains("\x1b]633;E;"), "{sh:?}: {out:?}");
        });
    }

    /// `PS1=<ps1>`로 둔 뒤 `body`를 돌리고 PS1을 찍어 되읽는다. 표지가 들어 있는지 본다
    fn ps1_after(sh: Shell, ps1: &str, body: &str) -> String {
        let show = match sh {
            Shell::Zsh => "print -r -- \"PS1=$PS1\"",
            // 찍는 명령이 사람이 친 명령으로 읽혀 PS1이 되돌려지지 않게 덫이 부르는 함수를 먼저 비운다(함수 정의는 덫에 걸리지 않는다)
            _ => "_bt_preexec() { :; }\nprintf 'PS1=%s\\n' \"$PS1\"",
        };
        // 작은따옴표로 넘긴다: 글 안의 작은따옴표는 `'\\''`로 끊어 잇는다
        let quoted = ps1.replace('\'', "'\\''");
        let out = run_script(sh, Some(""), None, &format!("PS1='{quoted}'; {body}; {show}"));
        // PS1 안에 줄바꿈이 있을 수 있으니 마지막 `PS1=` 뒤를 통째로 읽는다
        out.rsplit_once("PS1=")
            .map(|(_, v)| v.strip_suffix('\n').unwrap_or(v).to_string())
            .unwrap_or_default()
    }

    fn precmd_only(sh: Shell) -> &'static str {
        match sh {
            Shell::Zsh => "_bt_precmd; _bt_precmd_prompt",
            _ => "_bt_precmd",
        }
    }

    /// 입력 칸을 가르는 표지(#338): PS1 끝에 `133;B`, 앞에 `133;A;cl=line`(zsh) 또는 `133;P;k=i`(bash는 A를 한 번 따로 찍는다)
    #[test]
    fn prompt_marks_open_the_input_area_at_the_end_of_ps1() {
        each_shell(|sh| {
            let ps1 = ps1_after(sh, "$ ", precmd_only(sh));
            match sh {
                Shell::Zsh => assert_eq!(ps1, "%{\x1b]133;A;cl=line\x07%}$ %{\x1b]133;B\x07%}"),
                _ => assert_eq!(ps1, "\\[\\e]133;P;k=i\\a\\]$ \\[\\e]133;B\\a\\]"),
            }
        });
    }

    #[test]
    fn prompt_marks_are_not_added_twice_and_are_removed_before_the_command() {
        each_shell(|sh| {
            let marked = ps1_after(sh, "$ ", precmd_only(sh));
            // 명령 없이 프롬프트가 다시 와도(빈 줄에서 Enter) 같은 값이다
            let again = ps1_after(sh, "$ ", &format!("{0}; {0}", precmd_only(sh)));
            assert_eq!(again, marked, "{sh:?}: 표지가 두 번 들어감");
            // 명령 앞에서는 표지를 더하기 전의 PS1로 돌아간다
            let body = match sh {
                Shell::Zsh => "_bt_precmd; _bt_precmd_prompt; _bt_preexec 'ls'",
                _ => "_bt_precmd; : ls",
            };
            assert_eq!(ps1_after(sh, "$ ", body), "$ ", "{sh:?}");
        });
    }

    #[test]
    fn multiline_prompts_mark_following_lines_as_continuation() {
        each_shell(|sh| match sh {
            Shell::Zsh => {
                let ps1 = ps1_after(sh, "~\n$ ", precmd_only(sh));
                assert!(ps1.contains("~\n%{\x1b]133;P;k=s\x07%}$ "), "{ps1:?}");
            }
            _ => {
                // bash는 글자 그대로의 `\n`(프롬프트 이스케이프)만 바꾼다
                let ps1 = ps1_after(sh, "~\\n$ ", precmd_only(sh));
                assert!(ps1.contains("\\n\\[\\e]133;P;k=s\\a\\]$ "), "{ps1:?}");
            }
        });
    }

    /// 명령 치환·매개변수 확장 안의 줄바꿈 뒤에는 이어진 프롬프트 표지를 넣지 않는다(#991, kitty cd2b83ab).
    /// 넣으면 표지가 그 명령의 일부가 되어 프롬프트가 깨진다. 경우는 kitty `test_bash_secondary_prompt_mark`에서 옮겼다
    #[test]
    fn continuation_marks_stay_out_of_command_substitutions() {
        // (PS1, 표지 개수). `N`은 줄바꿈 자리: bash는 `\n` 두 글자, zsh는 진짜 줄바꿈
        const CASES: [(&str, usize); 17] = [
            ("aNb> ", 1),
            ("uN(venv) $(echo br)${x:+[$x]}> ", 1),
            ("wN`echo d`> ", 1),
            ("${x:+N}> ", 0),
            ("$(printf %s \"aN\")> ", 0),
            ("`echo \"aN\"`> ", 0),
            ("$(echo aNecho b)> ", 0),
            ("$(case $x in 1) echo \"zN\";; esac)> ", 0),
            ("topN$(echo aNecho b)N> ", 2),
            ("no newline> ", 0),
            // #1007: 따옴표 안의 괄호는 바깥 괄호의 짝이 아니다
            ("$(echo aNecho \"(\" )> ", 0),
            ("$(echo aNecho ')' )N> ", 1),
            ("$(echo \"`\"Necho b)> ", 0),
            // 치환 밖의 따옴표·괄호는 글자일 뿐이다
            ("(Bob's venv)N> ", 1),
            ("\"$(echo \"aN\")\"N> ", 1),
            ("$(( 1 + 2 ))N> ", 1),
            ("aN:) > ", 1),
        ];
        each_shell(|sh| {
            let (nl, mark, pre) = match sh {
                Shell::Zsh => ("\n", "%{\x1b]133;P;k=s\x07%}", "setopt promptsubst; "),
                _ => ("\\n", "\\[\\e]133;P;k=s\\a\\]", ""),
            };
            for (case, want) in CASES {
                let ps1 = case.replace('N', nl);
                let got = ps1_after(sh, &ps1, &format!("{pre}{}", precmd_only(sh)));
                assert_eq!(got.matches(mark).count(), want, "{sh:?} {ps1:?}: {got:?}");
                // 표지를 지우면 처음 PS1이 그대로 들어 있다(치환 안의 글을 건드리지 않았다)
                assert!(got.replace(mark, "").contains(&ps1), "{sh:?} {ps1:?}: {got:?}");
            }
        });
    }

    /// bash의 프롬프트 이스케이프(#1007): `\\n`은 글자 `\n`이라 줄바꿈이 아니고, 8진 이스케이프가 구분자를 만들면 거기서 그만둔다.
    /// 색에 쓰는 `\033`·`\001`과 `\D{…}`는 지나간다
    #[test]
    fn bash_prompt_escapes_do_not_fool_the_continuation_mark() {
        if !have(&bash_prog()) {
            return;
        }
        let mark = "\\[\\e]133;P;k=s\\a\\]";
        let cases: [(&str, usize); 7] = [
            (r"x\\n> ", 0),
            (r"x\\\\\n> ", 1),
            (r"\[\033[32m\]a\n\[\033[0m\]> ", 1),
            (r"\D{%H:%M}\n> ", 1),
            (r"$(echo a\necho \051)> ", 0),
            (r"$(echo a\necho \050 \051)\n> ", 0),
            (r"\$(not a call\n> ", 1),
        ];
        for (ps1, want) in cases {
            let got = ps1_after(Shell::Bash, ps1, precmd_only(Shell::Bash));
            assert_eq!(got.matches(mark).count(), want, "{ps1:?}: {got:?}");
            assert!(got.replace(mark, "").contains(ps1), "{ps1:?}: {got:?}");
        }
    }

    /// zsh는 `promptsubst`가 꺼져 있으면 `$(`가 글자일 뿐이라 줄바꿈마다 표지를 넣는다(지금까지와 같다)
    #[test]
    fn zsh_without_promptsubst_marks_every_newline() {
        if !have("zsh") {
            return;
        }
        let got = ps1_after(Shell::Zsh, ":)\n$ ", precmd_only(Shell::Zsh));
        assert!(got.contains(":)\n%{\x1b]133;P;k=s\x07%}$ "), "{got:?}");
    }

    /// zsh: PS1이 홀로 `%`로 끝나면 표지의 `%{`와 붙어 표지를 삼킨다. `%%`로 쓴다
    #[test]
    fn zsh_trailing_percent_in_ps1_does_not_swallow_the_mark() {
        if !have("zsh") {
            return;
        }
        let ps1 = ps1_after(Shell::Zsh, "x%", precmd_only(Shell::Zsh));
        assert!(ps1.contains("x%%%{\x1b]133;B\x07%}"), "{ps1:?}");
    }

    /// bash: 빈 줄에서 Enter만 치면 명령 없이 `PROMPT_COMMAND`가 다시 돈다. 그 첫 명령 `_bt_status` 앞의 DEBUG 덫은
    /// 사람이 친 명령이 아니므로 명령 글(633;E)·시작(C)·끝(D)을 보내지 않는다(#342, Ghostty `bash-preexec`의 `__bp_in_prompt_command`)
    #[test]
    fn bash_empty_enter_is_not_a_command() {
        if !have(&bash_prog()) {
            return;
        }
        // 프롬프트 → 빈 Enter(PROMPT_COMMAND의 `_bt_status`, `_bt_precmd`) → 다음 프롬프트
        let empty_enter = "_bt_precmd; _bt_status; _bt_precmd";
        let out = run_script(Shell::Bash, Some(""), None, empty_enter);
        assert!(!out.contains("\x1b]633;E"), "명령 글이 나옴: {out:?}");
        assert!(!out.contains("\x1b]133;C"), "명령 시작이 나옴: {out:?}");
        assert!(!out.contains("\x1b]133;D"), "명령 끝이 나옴: {out:?}");
        assert_eq!(out.matches("\x1b]133;A;").count(), 2, "프롬프트 표지는 두 번: {out:?}");
        // 표지는 한 벌만 남는다
        assert_eq!(
            ps1_after(Shell::Bash, "$ ", empty_enter),
            ps1_after(Shell::Bash, "$ ", "_bt_precmd")
        );
        // 그 뒤에 친 명령은 그대로 명령이다
        let out = run_script(Shell::Bash, Some(""), None, &format!("{empty_enter}; : ls"));
        assert_eq!(out.matches("\x1b]133;C").count(), 1, "{out:?}");
        assert!(out.contains("\x1b]633;E;: ls\x07"), "{out:?}");
    }

    /// 명령 글의 `;`와 `\`는 VS Code 규칙(`\x3b`, `\\`)으로 적는다(#974). 읽는 쪽이 첫 `;`에서 끊으므로, 그대로 보내면 명령이 잘린다
    #[test]
    fn command_text_escapes_semicolon_and_backslash() {
        each_shell(|sh| {
            let script = match sh {
                Shell::Zsh => r"_bt_precmd; _bt_precmd_prompt; _bt_preexec ': a;b\c'",
                _ => r"_bt_precmd; : 'a;b\c'",
            };
            let out = run_script(sh, Some(""), None, script);
            assert!(out.contains(r"a\x3bb\\c"), "{sh:?}: {out:?}");
            assert!(!out.contains("a;b"), "{sh:?}: ;가 그대로 나감: {out:?}");
        });
    }

    /// `BT_TEST_BASH`로 고른 bash가 스크립트 시험에서 정말 돈다(#1025). 이름 `bash`만 쓰면 자식의 PATH로 찾아
    /// 다른 bash가 돌았다
    #[test]
    fn script_tests_run_the_bash_that_was_asked_for() {
        let want = bash_prog();
        if want == "bash" {
            return;
        }
        let direct = std::process::Command::new(&want)
            .args(["--norc", "-c", "echo $BASH_VERSION"])
            .output()
            .unwrap();
        let direct = String::from_utf8_lossy(&direct.stdout).trim().to_string();
        let got = run_script(Shell::Bash, Some(""), None, "echo \"v=$BASH_VERSION\"");
        assert!(
            got.contains(&format!("v={direct}")),
            "고른 bash {want}({direct})가 아니다: {got:?}"
        );
    }

    /// 대화형 bash에 표준 입력으로 `lines`를 넣어 돌린 표준 출력. `-c`와 달리 친 줄이 기록(history)에 들어간다
    fn run_bash_interactive(lines: &str) -> String {
        use std::io::Write;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/shell-integration");
        let script = root.join("bash/kkaebi.bash").canonicalize().unwrap();
        let mut child = std::process::Command::new(bash_prog())
            .args(["--norc", "--noprofile", "-i"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", "/nonexistent")
            .env("HISTFILE", "/dev/null")
            .env("HISTCONTROL", "ignorespace")
            .env("BT_SHELL_FEATURES", "")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let input = format!(". '{}'\n{lines}", script.display());
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// bash의 명령 글은 친 줄 전체다(#1021). `BASH_COMMAND`는 단순 명령 하나라 `;`·`&&`·`|` 뒤가 빠진다.
    /// 기록에 들어가지 않은 줄(공백으로 시작, `HISTCONTROL=ignorespace`)은 `history 1`이 앞 줄을 주므로 `BASH_COMMAND`로 물러난다
    #[test]
    fn bash_command_text_is_the_whole_typed_line() {
        if !have(&bash_prog()) {
            return;
        }
        let out = run_bash_interactive("echo one; echo \"two;three\"\ntrue && echo x | cat\n  echo hidden\nexit\n");
        let texts: Vec<&str> = out
            .split("\x1b]633;E;")
            .skip(1)
            .map(|s| s.split('\x07').next().unwrap_or(""))
            .collect();
        assert_eq!(
            texts,
            [
                r#"echo one\x3b echo "two\x3bthree""#,
                "true && echo x | cat",
                "echo hidden",
                "exit"
            ],
            "{out:?}"
        );
    }

    /// 폴더 이름은 믿을 수 없는 글이다(Ghostty main #14859). 이름 안의 ESC·BEL이 OSC 7을 일찍 끝내고 다른 OSC(52 클립보드 쓰기 등)를 끼우면 안 된다
    #[test]
    fn cwd_report_drops_control_bytes_from_the_directory_name() {
        each_shell(|sh| {
            let base = std::env::temp_dir().join(format!("bt-cwd-{}-{sh:?}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            // 진짜 BEL·ESC가 든 이름과, 글자 그대로의 역슬래시 이름
            for (name, shown) in [
                ("x\u{7}\u{1b}]52;c;SGVsbG8=\u{7}", "x]52;c;SGVsbG8="),
                ("x\\a\\e]52;c;SGVsbG8=\\a", "x\\a\\e]52;c;SGVsbG8=\\a"),
            ] {
                let dir = base.join(name);
                std::fs::create_dir_all(&dir).unwrap();
                let out = run_script_in(sh, Some(""), None, Some(&dir), "_bt_precmd");
                assert!(!out.contains("\x1b]52"), "{sh:?} {name:?}: 다른 OSC가 끼었다: {out:?}");
                let (_, after) = out
                    .split_once("\x1b]7;")
                    .unwrap_or_else(|| panic!("{sh:?}: OSC 7 없음: {out:?}"));
                let (seg, _) = after.split_once('\x07').unwrap_or_else(|| panic!("{sh:?}: {out:?}"));
                assert!(seg.starts_with("kitty-shell-cwd://"), "{sh:?}: {seg:?}");
                assert!(seg.ends_with(shown), "{sh:?} {name:?}: {seg:?}");
                assert!(!seg.chars().any(char::is_control), "{sh:?}: {seg:?}");
            }
            let _ = std::fs::remove_dir_all(&base);
        });
    }

    /// zsh: 다른 훅이 PS1을 다시 만들어 표지가 빠져도 줄 편집기가 시작할 때(zle-line-init) B를 보강한다(Ghostty zsh). 사용자의 같은 이름 위젯은 그대로 부른다
    #[test]
    fn zsh_line_init_adds_b_when_ps1_has_no_marks_and_keeps_user_widgets() {
        if !have("zsh") {
            return;
        }
        let z = |body: &str| run_script(Shell::Zsh, Some(""), None, &format!("zmodload zsh/zle\n{body}"));
        // 사용자의 위젯이 없을 때: 우리 함수를 위젯으로 건다
        let out = z("_bt_precmd; print -r -- \"W=$widgets[zle-line-init]\"");
        assert!(out.contains("W=user:_bt_zle_line_init"), "{out:?}");
        // 사용자의 위젯이 있을 때: 이름을 옮겨 두고 우리 함수가 끝에 부른다
        let out = z("zle-line-init() { :; }; zle -N zle-line-init; _bt_precmd; \
                     print -r -- \"W=$widgets[zle-line-init]\"; print -r -- \"O=$widgets[._bt_orig_zle-line-init]\"; \
                     print -r -- \"F=$functions[_bt_zle_line_init]\"");
        assert!(out.contains("W=user:_bt_zle_line_init"), "{out:?}");
        assert!(out.contains("O=user:zle-line-init"), "{out:?}");
        assert!(out.contains("._bt_orig_zle-line-init"), "{out:?}");
        // add-zle-hook-widget으로 걸린 위젯이면 같은 방식으로 더한다(위젯을 감싸면 그 도구가 깨진다)
        let out = z(
            "autoload -Uz add-zle-hook-widget; f() { :; }; add-zle-hook-widget line-init f; _bt_precmd; \
                     print -r -- \"W=$widgets[zle-line-init]\"; print -r -- \"H=$zle_hook_widgets\"; \
                     print -r -- \"L=${(j: :)${(k)widgets[(R)*_bt_zle_line_init*]}}\"",
        );
        assert!(out.contains("W=user:azhw:zle-line-init"), "{out:?}");
        // 두 번째 프롬프트에서 다시 걸지 않는다(두 번 감싸면 B가 두 번 나간다)
        let out = z("zle-line-init() { :; }; zle -N zle-line-init; _bt_precmd; _bt_precmd; \
                     print -r -- \"F=$functions[_bt_zle_line_init]\"");
        assert_eq!(out.matches("._bt_orig_zle-line-init").count(), 1, "{out:?}");
        // 위젯 본문: PS1에 표지가 없으면 P와 B를 보내고, 있으면 보내지 않는다
        let out = z("PS1='$ '; _bt_zle_line_init");
        assert!(out.contains("\x1b]133;P;k=i\x07\x1b]133;B\x07"), "{out:?}");
        let out = z("PS1='$ '; _bt_precmd; _bt_precmd_prompt; _bt_zle_line_init");
        assert!(!out.contains("\x1b]133;B"), "표지가 있는데 B를 또 보냈다: {out:?}");
    }

    // ---- fish·nushell·elvish: XDG_DATA_DIRS로 싣는다(Ghostty setupXdgDataDirs) ----

    #[test]
    fn detects_fish_nushell_elvish() {
        assert_eq!(Shell::detect("/opt/homebrew/bin/fish"), Some(Shell::Fish));
        assert_eq!(Shell::detect("-fish"), Some(Shell::Fish));
        assert_eq!(Shell::detect("/opt/homebrew/bin/nu"), Some(Shell::Nushell));
        assert_eq!(Shell::detect("/usr/local/bin/elvish"), Some(Shell::Elvish));
        assert_eq!(Shell::detect("/usr/bin/nushell"), None);
    }

    #[test]
    fn xdg_data_dirs_gets_our_dir_first_and_keeps_the_rest() {
        let d = Path::new("/tmp/bt-x/shell-integration/0.1");
        assert_eq!(
            xdg_data_dirs_with(Some("/opt/share:/usr/share"), d).as_deref(),
            Some("/tmp/bt-x/shell-integration/0.1:/opt/share:/usr/share")
        );
        // 변수가 없으면 기본값(XDG 규격)을 잃지 않게 함께 둔다
        assert_eq!(
            xdg_data_dirs_with(None, d).as_deref(),
            Some("/tmp/bt-x/shell-integration/0.1:/usr/local/share:/usr/share")
        );
        // 빈 값이면 우리 폴더만(Ghostty prependEnv)
        assert_eq!(
            xdg_data_dirs_with(Some(""), d).as_deref(),
            Some("/tmp/bt-x/shell-integration/0.1")
        );
        // 목록 구분자(:)나 제어 문자가 든 폴더, 절대 경로가 아닌 폴더는 목록을 깨므로 싣지 않는다
        for bad in ["/tmp/a:b", "/tmp/a\nb", "/tmp/a\u{1b}b", "rel/dir"] {
            assert_eq!(xdg_data_dirs_with(Some("/opt/share"), Path::new(bad)), None, "{bad:?}");
        }
    }

    #[test]
    fn fish_nushell_elvish_get_xdg_data_dirs_and_no_other_changes() {
        let f = ShellFeatures::default();
        for mode in ["fish", "nushell", "elvish"] {
            let mut o = SpawnOptions::default();
            apply(&mut o, Path::new("/x/si"), mode, &f, Some(Path::new("/opt/bt")));
            let xdg = env_of(&o, "XDG_DATA_DIRS").unwrap_or_else(|| panic!("{mode}: XDG_DATA_DIRS 없음"));
            assert!(xdg.starts_with("/x/si"), "{mode}: 우리 폴더가 맨 앞: {xdg}");
            assert_eq!(env_of(&o, "BT_SHELL_INTEGRATION_XDG_DIR"), Some("/x/si"), "{mode}");
            assert_eq!(env_of(&o, "BT_SHELL_INTEGRATION_DIR"), Some("/x/si"), "{mode}");
            assert_eq!(env_of(&o, "BT_SHELL_FEATURES"), Some("cursor,title,path"), "{mode}");
            assert_eq!(env_of(&o, "BT_BIN_DIR"), Some("/opt/bt"), "{mode}");
            // 사용자의 시작 파일은 건드리지 않는다: ZDOTDIR·bash 인자도, 셸 프로그램·인자도 그대로
            assert!(env_of(&o, "ZDOTDIR").is_none(), "{mode}");
            assert!(o.program.is_none() && o.args.is_empty(), "{mode}");
        }
        // 목록을 깨는 폴더면 아무것도 싣지 않는다
        let mut o = SpawnOptions::default();
        apply(&mut o, Path::new("/x:y"), "fish", &f, None);
        assert!(o.env.is_empty(), "{:?}", o.env);
    }

    /// 파일이 모두 풀리고, 셸이 XDG_DATA_DIRS 아래에서 찾는 이름 그대로 놓인다
    #[test]
    fn fish_nushell_elvish_scripts_sit_where_the_shells_look() {
        for rel in [
            "fish/vendor_conf.d/kkaebi-shell-integration.fish",
            "nushell/vendor/autoload/kkaebi.nu",
            "elvish/lib/kkaebi-integration.elv",
        ] {
            assert!(FILES.iter().any(|(r, t)| *r == rel && !t.is_empty()), "{rel}");
        }
    }

    // ---- PowerShell(#1151) ----

    #[test]
    fn detects_powershell_by_name_on_both_path_styles() {
        for p in [
            "/usr/local/bin/pwsh",
            "pwsh",
            "-pwsh",
            "C:\\Program Files\\PowerShell\\7\\pwsh.exe",
            "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
            "PWSH.EXE",
        ] {
            assert_eq!(Shell::detect(p), Some(Shell::Powershell), "{p}");
        }
        // 이름만 비슷한 것은 셸로 보지 않는다
        for p in [
            "/usr/bin/pwsh-preview-x",
            "C:\\Windows\\System32\\cmd.exe",
            "/bin/powershellx",
        ] {
            assert_eq!(Shell::detect(p), None, "{p}");
        }
    }

    #[test]
    fn powershell_script_is_bundled() {
        assert!(
            FILES
                .iter()
                .any(|(r, t)| *r == "powershell/kkaebi.ps1" && !t.is_empty()),
            "powershell/kkaebi.ps1이 FILES에 없다"
        );
    }

    fn fake_pwsh_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bt-pwsh-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("pwsh"), "").unwrap();
        d
    }

    #[test]
    fn powershell_mode_launches_pwsh_with_the_script_command_and_env() {
        let d = fake_pwsh_dir("mode");
        let f = ShellFeatures::default();
        let mut o = SpawnOptions::default();
        // 지금 셸이 zsh여도 mode가 powershell이면 PATH의 pwsh를 띄운다
        apply_in(
            &mut o,
            Path::new("/x/si"),
            "powershell",
            &f,
            Some(Path::new("/opt/bt")),
            "/bin/zsh",
            Some(d.as_os_str()),
        );
        assert_eq!(o.program.as_deref(), Some(d.join("pwsh").to_str().unwrap()));
        assert_eq!(o.args, powershell_args());
        assert_eq!(o.args[..3], ["-NoLogo", "-NoExit", "-Command"]);
        assert!(
            !o.args.iter().any(|a| a == "-NoProfile"),
            "사용자의 프로필은 읽혀야 한다"
        );
        // 폴더는 인자가 아니라 환경 변수로 간다(따옴표·이스케이프 문제를 만들지 않는다)
        assert!(!o.args.join(" ").contains("/x/si"));
        assert_eq!(env_of(&o, "BT_SHELL_INTEGRATION_DIR"), Some("/x/si"));
        assert_eq!(env_of(&o, "BT_SHELL_FEATURES"), Some("cursor,title,path"));
        assert_eq!(env_of(&o, "BT_BIN_DIR"), Some("/opt/bt"));
        assert!(env_of(&o, "ZDOTDIR").is_none() && env_of(&o, "XDG_DATA_DIRS").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn powershell_mode_without_pwsh_adds_nothing() {
        let empty = std::env::temp_dir().join(format!("bt-pwsh-none-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        let mut o = SpawnOptions::default();
        apply_in(
            &mut o,
            Path::new("/x/si"),
            "powershell",
            &ShellFeatures::default(),
            None,
            "/bin/zsh",
            Some(empty.as_os_str()),
        );
        assert!(o.program.is_none() && o.args.is_empty() && o.env.is_empty(), "{o:?}");
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn detect_mode_keeps_a_powershell_login_shell() {
        let mut o = SpawnOptions::default();
        apply_in(
            &mut o,
            Path::new("/x/si"),
            "detect",
            &ShellFeatures::default(),
            None,
            "/usr/local/bin/pwsh",
            None,
        );
        assert_eq!(o.program.as_deref(), Some("/usr/local/bin/pwsh"));
        assert_eq!(o.args, powershell_args());
        // 다른 셸 이름이면 detect는 PowerShell로 가지 않는다
        let mut o = SpawnOptions::default();
        apply_in(
            &mut o,
            Path::new("/x/si"),
            "detect",
            &ShellFeatures::default(),
            None,
            "/bin/sh",
            None,
        );
        assert!(o.program.is_none() && o.env.is_empty());
    }

    #[test]
    fn powershell_program_prefers_pwsh_then_powershell_and_skips_relative_dirs() {
        let path = std::env::join_paths(["rel/bin", "/a", "/b"]).unwrap();
        let has = |files: &'static [&'static str]| move |p: &Path| files.contains(&p.to_str().unwrap());
        assert_eq!(
            powershell_program("/bin/sh", Some(&path), "", has(&["/b/pwsh", "/a/powershell"])).as_deref(),
            Some("/b/pwsh")
        );
        assert_eq!(
            powershell_program("/bin/sh", Some(&path), ".exe", has(&["/a/powershell.exe"])).as_deref(),
            Some("/a/powershell.exe")
        );
        // 상대 경로 폴더의 파일은 믿지 않는다(작업 폴더에 심어 둔 가짜)
        assert_eq!(
            powershell_program("/bin/sh", Some(&path), "", has(&["rel/bin/pwsh"])),
            None
        );
        assert_eq!(powershell_program("/bin/sh", None, "", has(&[])), None);
        assert_eq!(
            powershell_program("C:\\x\\pwsh.exe", None, ".exe", has(&[])).as_deref(),
            Some("C:\\x\\pwsh.exe")
        );
    }
}

/// PowerShell 스크립트 시험(#1151). `pwsh -NoProfile`로 스크립트를 읽어 나온 바이트를 본다. 윈도우·유닉스 모두에서 돈다.
/// pwsh가 없으면 건너뛰지만, 환경 변수 `BT_REQUIRE_PWSH`가 있으면(CI) 없는 것이 실패다
#[cfg(test)]
mod pwsh_tests {
    use std::process::Command;

    const SCRIPT: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/shell-integration/powershell/kkaebi.ps1"
    );

    /// pwsh 한 번에 쓸 캐시·데이터·설정 폴더(`XDG_*`, 리눅스·macOS의 PowerShell이 따름). 끝나면 지운다.
    /// 여러 pwsh가 같은 캐시(시작 JIT 프로필 `StartupProfileData-NonInteractive`)를 함께 쓰지 않게 한다(#1161)
    struct PrivateDirs {
        root: std::path::PathBuf,
    }

    impl PrivateDirs {
        fn new() -> Self {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!("kk-pwsh-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&root).unwrap();
            PrivateDirs { root }
        }

        fn envs(&self) -> Vec<(&'static str, std::ffi::OsString)> {
            [
                ("XDG_CACHE_HOME", "cache"),
                ("XDG_DATA_HOME", "data"),
                ("XDG_CONFIG_HOME", "config"),
            ]
            .into_iter()
            .map(|(k, d)| (k, self.root.join(d).into_os_string()))
            .collect()
        }

        /// 실패 글에 붙일 폴더 안 파일 목록(경로와 크기)
        fn listing(&self) -> String {
            fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
                let Ok(rd) = std::fs::read_dir(dir) else { return };
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(&p, root, out);
                    } else {
                        let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                        out.push(format!("{} {len}", p.strip_prefix(root).unwrap_or(&p).display()));
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.root, &self.root, &mut out);
            out.sort();
            out.join(", ")
        }
    }

    impl Drop for PrivateDirs {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn pwsh() -> Option<String> {
        let name = std::env::var("BT_TEST_PWSH")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "pwsh".into());
        let dirs = PrivateDirs::new();
        let ok = Command::new(&name)
            .args(["-NoProfile", "-NonInteractive", "-Command", "exit 0"])
            .envs(dirs.envs())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok && std::env::var_os("BT_REQUIRE_PWSH").is_some() {
            panic!("BT_REQUIRE_PWSH가 있는데 pwsh({name})를 띄우지 못했다");
        }
        ok.then_some(name)
    }

    /// pwsh 시험 실패 글: 종료 상태, stderr 전체, 그 자리에서 다시 잰 것(`probe`)
    fn failure_report(status: &str, stderr: &str, probe: impl FnOnce() -> String) -> String {
        format!(
            "pwsh 실패: {status}\nstderr:\n{stderr}\n실패 직후 다시 띄운 pwsh: {}",
            probe()
        )
    }

    /// 실패 직후 pwsh를 다시 띄워 판과 빈 명령의 성공 여부를 잰다. pwsh 자체가 망가졌는지(빈 명령도 실패),
    /// 스크립트를 돌릴 때만 죽는지를 가른다
    fn probe(name: &str) -> String {
        let run = |cmd: &str| {
            let dirs = PrivateDirs::new();
            Command::new(name)
                .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
                .envs(dirs.envs())
                .output()
                .map(|o| format!("{:?} {}", o.status, String::from_utf8_lossy(&o.stdout).trim()))
                .unwrap_or_else(|e| format!("띄우지 못함: {e}"))
        };
        format!(
            "판 [{}], 빈 명령 [{}]",
            run("$PSVersionTable.PSVersion.ToString()"),
            run("exit 0")
        )
    }

    #[test]
    fn each_pwsh_gets_its_own_cache_data_and_config_dirs() {
        // #1161: 새 러너의 첫 시험에서 네 pwsh가 같은 캐시(시작 JIT 프로필)를 함께 쓰다 깨진 것으로 보인다.
        // 띄울 때마다 따로 폴더를 주고, 끝나면 지운다
        let a = PrivateDirs::new();
        let b = PrivateDirs::new();
        assert_ne!(a.root, b.root);
        for (k, v) in a.envs() {
            assert!(std::path::Path::new(&v).starts_with(&a.root), "{k}={v:?}");
        }
        let keys: Vec<_> = a.envs().into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME"]);
        let root = a.root.clone();
        assert!(root.is_dir());
        drop(a);
        assert!(!root.exists(), "끝나면 지운다");
    }

    /// 위 폴더 나누기의 전제: 리눅스·macOS의 pwsh는 시작 JIT 프로필을 `XDG_CACHE_HOME/powershell`에 쓴다.
    /// 전제가 틀리면 폴더를 나눠도 함께 쓰는 파일이 남으므로 시험으로 본다(윈도우는 `LOCALAPPDATA`를 써서 보지 않는다)
    #[cfg(unix)]
    #[test]
    fn pwsh_writes_its_startup_profile_into_the_private_cache() {
        let Some(name) = pwsh() else { return };
        let dirs = PrivateDirs::new();
        let out = Command::new(&name)
            .args(["-NoProfile", "-NonInteractive", "-Command", "exit 0"])
            .envs(dirs.envs())
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let listing = dirs.listing();
        assert!(listing.contains("cache/powershell/StartupProfileData"), "{listing}");
    }

    #[test]
    fn pwsh_failure_report_keeps_what_tells_causes_apart() {
        // #1161: CI에서 가끔 네 시험이 함께 죽었다(`Stack overflow`, 깨진 어셈블리 이름). 다시 나면 원인을 가르도록
        // 종료 상태·stderr 전체와, 그 자리에서 pwsh를 다시 띄운 결과(판, 빈 명령)를 남긴다
        let report = failure_report("exit status: 134", "Stack overflow.\n   at X", || {
            "판 7.6.10, 빈 명령 성공".into()
        });
        assert!(report.contains("exit status: 134"), "{report}");
        assert!(report.contains("Stack overflow.\n   at X"), "{report}");
        assert!(report.contains("판 7.6.10, 빈 명령 성공"), "{report}");
    }

    /// 스크립트를 읽고 `body`를 돌린 표준 출력(손실 UTF-8). pwsh가 없으면 `None`
    fn run(features: &str, bin_dir: Option<&str>, body: &str) -> Option<String> {
        let name = pwsh()?;
        let script = std::fs::canonicalize(SCRIPT).unwrap();
        let script = script.to_string_lossy().trim_start_matches(r"\\?\").replace('\'', "''");
        // 스크립트는 앱이 쓰는 것과 같은 길로 읽는다(스크립트 블록, 실행 정책을 타지 않는다)
        let cmd = format!(". ([scriptblock]::Create([IO.File]::ReadAllText('{script}'))); {body}");
        let dirs = PrivateDirs::new();
        let mut c = Command::new(&name);
        c.envs(dirs.envs());
        c.args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .env_remove("BT_BIN_DIR")
            .env("BT_SHELL_FEATURES", features);
        if let Some(b) = bin_dir {
            c.env("BT_BIN_DIR", b);
        }
        let out = c.output().expect("pwsh를 띄우지 못했다");
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let probe = || format!("{} / 이 실행의 캐시·데이터 폴더: [{}]", probe(&name), dirs.listing());
            panic!("{}", failure_report(&format!("{:?}", out.status), &stderr, probe));
        }
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn native_fail() -> &'static str {
        if cfg!(windows) {
            "cmd /c exit 3"
        } else {
            "sh -c 'exit 3'"
        }
    }

    #[test]
    fn prompt_wraps_the_original_with_a_then_cwd_then_b_and_no_d_before_any_command() {
        let Some(out) = run("", None, "[Console]::Out.Write((prompt))") else {
            return;
        };
        let a = out
            .find("\x1b]133;A;cl=line\x07")
            .unwrap_or_else(|| panic!("A가 없다: {out:?}"));
        let cwd = out
            .find("\x1b]7;kitty-shell-cwd://")
            .unwrap_or_else(|| panic!("OSC 7이 없다: {out:?}"));
        let ps = out
            .find("PS ")
            .unwrap_or_else(|| panic!("원래 프롬프트 글이 없다: {out:?}"));
        assert!(a < cwd && cwd < ps, "{out:?}");
        assert!(out.ends_with("\x1b]133;B\x07"), "B로 끝나야 한다: {out:?}");
        assert!(!out.contains("133;D"), "명령이 돌기 전에는 D가 없다: {out:?}");
        // 기능을 모두 껐으므로 커서·제목은 없다
        assert!(!out.contains("\x1b[5 q") && !out.contains("\x1b]2;"), "{out:?}");
    }

    #[test]
    fn osc7_path_is_a_plain_absolute_path_with_a_slash_before_the_drive() {
        let Some(out) = run("", None, "[Console]::Out.Write((prompt))") else {
            return;
        };
        let rest = out
            .split("\x1b]7;kitty-shell-cwd://")
            .nth(1)
            .unwrap_or_else(|| panic!("{out:?}"));
        let url = rest.split('\x07').next().unwrap();
        let path = &url[url.find('/').unwrap()..];
        assert!(!path.contains('\\'), "역슬래시가 남았다: {path:?}");
        if cfg!(windows) {
            let b = path.as_bytes();
            assert!(b[1].is_ascii_alphabetic() && &path[2..4] == ":/", "{path:?}");
        } else {
            assert!(path.starts_with('/'), "{path:?}");
        }
    }

    #[test]
    fn command_marks_then_next_prompt_report_the_exit_code() {
        let body = format!(
            "[Console]::Out.Write((__Kkaebi-CommandMarks 'echo a;b\\c')); {}; [Console]::Out.Write((prompt))",
            native_fail()
        );
        let Some(out) = run("", None, &body) else { return };
        // 명령 글의 ;는 \x3b, \는 \\로 적고, 그 뒤에 C
        assert!(
            out.starts_with("\x1b]633;E;echo a\\x3bb\\\\c\x07\x1b]133;C\x07"),
            "{out:?}"
        );
        assert!(
            out.contains("\x1b]133;D;3\x07"),
            "네이티브 종료 코드 3이 D로 나와야 한다: {out:?}"
        );
        assert!(
            out.find("133;D;3").unwrap() < out.find("133;A").unwrap(),
            "D는 A보다 앞: {out:?}"
        );
    }

    #[test]
    fn successful_command_reports_zero_and_empty_lines_are_not_commands() {
        let Some(out) = run(
            "",
            None,
            "[Console]::Out.Write((__Kkaebi-CommandMarks 'echo hi')); [Console]::Out.Write((prompt)); \
             [Console]::Out.Write('|'); [Console]::Out.Write((__Kkaebi-CommandMarks '   ')); [Console]::Out.Write((prompt))",
        ) else {
            return;
        };
        assert!(out.contains("133;D;0\x07"), "{out:?}");
        let (first, second) = out.split_once('|').unwrap();
        assert!(first.contains("133;C") && first.contains("133;D;0"), "{first:?}");
        assert!(
            !second.contains("133;C") && !second.contains("133;D"),
            "빈 줄은 명령이 아니다: {second:?}"
        );
    }

    #[test]
    fn features_cursor_and_title_are_sent_only_when_listed() {
        let Some(on) = run(
            "cursor,title",
            None,
            "[Console]::Out.Write((__Kkaebi-CommandMarks 'ls')); [Console]::Out.Write((prompt))",
        ) else {
            return;
        };
        assert!(on.contains("\x1b[0 q") && on.contains("\x1b[5 q"), "{on:?}");
        assert!(on.contains("\x1b]2;ls\x07"), "명령이 도는 동안 제목은 명령 글: {on:?}");
        assert!(
            on.matches("\x1b]2;").count() == 2,
            "프롬프트의 폴더 제목도 있어야 한다: {on:?}"
        );
        // 이름이 정확히 맞아야 켜진다(부분 일치·접두사는 켜지 않는다)
        let off = run(
            "cursors,xtitle",
            None,
            "[Console]::Out.Write((__Kkaebi-CommandMarks 'ls')); [Console]::Out.Write((prompt))",
        )
        .unwrap();
        assert!(
            !off.contains("\x1b[0 q") && !off.contains("\x1b[5 q") && !off.contains("\x1b]2;"),
            "{off:?}"
        );
    }

    #[test]
    fn path_feature_appends_bin_dir_once_and_only_for_plain_absolute_paths() {
        let tmp = std::env::temp_dir();
        let bin = tmp.to_string_lossy().trim_end_matches(['/', '\\']).to_string();
        let body = "$null = prompt; $null = prompt; [Console]::Out.Write([Environment]::NewLine + $env:PATH)";
        let Some(out) = run("path", Some(&bin), body) else {
            return;
        };
        let path = out.lines().last().unwrap();
        let sep = if cfg!(windows) { ';' } else { ':' };
        let n = path.split(sep).filter(|p| p.eq_ignore_ascii_case(&bin)).count();
        assert!(n == 1 && path.ends_with(&bin), "PATH 끝에 한 번만: n={n} {path:?}");
        // 상대 경로는 더하지 않는다
        let out = run("path", Some("rel/bin"), body).unwrap();
        assert!(!out.lines().last().unwrap().contains("rel/bin"), "{out:?}");
        // 기능이 꺼져 있으면 더하지 않는다
        let out = run("", Some(&bin), body).unwrap();
        assert!(!out.lines().last().unwrap().split(sep).any(|p| p == bin), "{out:?}");
    }
}
