//! 새 판 알림의 입출력(#1082): 상태 파일, 응답 받기(curl), Homebrew 실행, 다시 시작 도우미.
//! 무엇을 할지 정하는 순수한 부분은 `bt_core::update`에 있다. 밖으로 나가는 요청은 GitHub 릴리스 응답 하나뿐이고
//! (사용자·호스트 이름을 싣지 않는다), 설치는 Homebrew가 한다. Quarantine·Gatekeeper는 건드리지 않는다

use std::path::{Path, PathBuf};

use bt_core::update::{InstallMethod, Release, UpdateState};

/// 응답 JSON을 바꿔 끼우는 환경 변수(파일 경로나 http(s) 주소). 시험·실창 확인용
pub const ENV_FEED: &str = "KKAEBI_UPDATE_FEED";
/// brew 경로를 바꿔 끼우는 환경 변수. 시험에서 가짜 brew를 쓴다
pub const ENV_BREW: &str = "KKAEBI_BREW";
/// 설치 방법을 정해 주는 환경 변수(`cask`·`formula`·`manual`). 실창 확인용: 앱 묶음 밖에서도 설치 길을 거치게 한다
pub const ENV_METHOD: &str = "KKAEBI_UPDATE_METHOD";

/// 알릴 새 판과 알림 창의 단계(앱이 하나만 든다)
#[derive(Debug, Clone)]
pub struct Offer {
    pub release: Release,
    pub method: InstallMethod,
    pub phase: bt_core::update::Phase,
}

/// 상태 파일 자리(창 상태 파일 옆)
pub fn state_file() -> Option<PathBuf> {
    crate::state::path().map(|p| p.with_file_name("update.json"))
}

pub fn load_state(path: &Path) -> UpdateState {
    match std::fs::metadata(path) {
        Ok(m) if m.len() <= 16 * 1024 => std::fs::read_to_string(path)
            .map(|t| bt_core::update::parse_state(&t))
            .unwrap_or_default(),
        _ => UpdateState::default(),
    }
}

/// 임시 파일에 적고 이름을 바꿔 덮는다(중간에 끊겨도 반쪽 파일이 남지 않게)
pub fn save_state(path: &Path, state: &UpdateState) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bt_core::update::render_state(state))?;
    std::fs::rename(tmp, path)
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// brew 경로: 환경 변수가 있으면 그것(있는 파일만), 아니면 `/opt/homebrew/bin/brew`, `/usr/local/bin/brew`
pub fn find_brew(env: Option<&str>, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    if let Some(e) = env.filter(|e| !e.is_empty()) {
        let p = PathBuf::from(e);
        return exists(&p).then_some(p);
    }
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| exists(p))
}

pub fn method_from_env(v: Option<&str>) -> Option<InstallMethod> {
    match v? {
        "cask" => Some(InstallMethod::Cask),
        "formula" => Some(InstallMethod::Formula),
        "manual" => Some(InstallMethod::Manual),
        _ => None,
    }
}

/// 명령을 돌려 표준 출력을 얻는다(인자 배열, 셸을 거치지 않는다)
fn run_argv(argv: &[String]) -> std::io::Result<std::process::Output> {
    let (program, args) = argv.split_first().ok_or_else(|| std::io::Error::other("빈 명령"))?;
    std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
}

/// 응답 글을 얻는다. `source`가 http(s) 주소면 그 주소를, 파일 경로면 그 파일을, 없으면 GitHub를 curl로 받는다
pub fn fetch_feed(source: Option<&str>, version: &str) -> Result<String, String> {
    let max = bt_core::update::FEED_MAX_BYTES;
    let url = match source {
        None => Some(bt_core::update::FEED_URL),
        Some(s) if s.starts_with("https://") || s.starts_with("http://") => Some(s),
        Some(_) => None,
    };
    let bytes = match url {
        Some(url) => {
            let out = run_argv(&bt_core::update::curl_argv(url, version))
                .map_err(|e| format!("curl를 실행하지 못했습니다: {e}"))?;
            if !out.status.success() {
                log::debug!("업데이트 확인: curl 오류 {}", String::from_utf8_lossy(&out.stderr));
                return Err(match out.status.code() {
                    Some(c) => format!("서버에 연결하지 못했습니다(curl 종료 코드 {c})"),
                    None => "서버에 연결하지 못했습니다".into(),
                });
            }
            out.stdout
        }
        None => {
            let path = source.unwrap_or_default();
            let meta = std::fs::metadata(path).map_err(|e| format!("응답 파일을 읽지 못했습니다: {e}"))?;
            if meta.len() > max as u64 {
                return Err("응답이 너무 큽니다".into());
            }
            std::fs::read(path).map_err(|e| format!("응답 파일을 읽지 못했습니다: {e}"))?
        }
    };
    if bytes.len() > max {
        return Err("응답이 너무 큽니다".into());
    }
    String::from_utf8(bytes).map_err(|_| "응답이 글이 아닙니다".into())
}

/// 새 판을 확인한다(막힐 수 있다: 스레드에서 부른다). 새 판이 있으면 그 판과 설치 방법
pub fn check(
    source: Option<&str>,
    current: &str,
    skipped: Option<&str>,
    manual: bool,
    brew: Option<&Path>,
    forced: Option<InstallMethod>,
    exe: &Path,
) -> Result<Option<(Release, InstallMethod)>, String> {
    let text = fetch_feed(source, current)?;
    let feed = bt_core::update::parse_feed(&text)?;
    let Some(release) = bt_core::update::pick_update(feed, current, skipped, manual) else {
        return Ok(None);
    };
    let method = match (forced, brew) {
        (Some(InstallMethod::Manual), _) | (Some(_), None) => InstallMethod::Manual,
        (Some(m), Some(_)) => m,
        (None, brew) => {
            // brew를 물어보는 데 시간이 드니 앱 묶음 자리에서 도는 때만 묻는다
            let in_app = exe.starts_with("/Applications/Kkaebi.app/Contents/MacOS");
            let cask_listed = in_app
                && brew
                    .is_some_and(|b| run_argv(&bt_core::update::cask_probe_argv(b)).is_ok_and(|o| o.status.success()));
            bt_core::update::install_method(exe, brew, cask_listed)
        }
    };
    Ok(Some((release, method)))
}

/// 한 줄로 줄인 이유(제어 문자를 지우고 길이를 자른다). 마지막 줄을 쓰되, 글자가 하나도 없는 줄(`000` 같은
/// curl HTTP 코드, `---`)은 까닭이 되지 않으므로 마지막 `Error:` 줄을 쓰고 그것도 없으면 빈 글(#1094)
fn one_line(s: &str) -> String {
    let has_letter = |l: &str| l.chars().any(char::is_alphabetic);
    let mut lines = s.lines().rev().map(str::trim).filter(|l| !l.is_empty());
    let line = match lines.next() {
        Some(l) if has_letter(l) => l,
        Some(_) => s
            .lines()
            .rev()
            .map(str::trim)
            .find(|l| l.starts_with("Error:"))
            .unwrap_or(""),
        None => "",
    };
    bt_render::truncate(&bt_core::proto::printable(line), 100)
}

/// 설치 명령을 차례로 돌린다(막힌다: 스레드에서 부른다). 하나가 실패하면 멈추고 이유 한 줄을 돌려준다
pub fn run_install(method: InstallMethod, brew: &Path) -> Result<(), String> {
    let plan = bt_core::update::install_argvs(method, brew);
    if plan.is_empty() {
        return Err("이 설치 방법은 brew로 설치하지 않습니다".into());
    }
    for argv in &plan {
        let out = run_argv(argv).map_err(|e| format!("brew를 실행하지 못했습니다: {e}"))?;
        let (so, se) = (
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        log::info!("brew {}: {}\n{so}{se}", argv[1..].join(" "), out.status);
        if !out.status.success() {
            let why = one_line(&se);
            let why = if why.is_empty() { one_line(&so) } else { why };
            return Err(if why.is_empty() {
                format!("brew {}가 오류로 끝났습니다({})", argv[1], out.status)
            } else {
                why
            });
        }
    }
    Ok(())
}

/// 윈도우: 자동 업데이트(Homebrew 설치, ADR-114)는 없다. 다시 시작 도우미도 없다(#1145)
#[cfg(windows)]
pub fn spawn_relaunch(_app: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "윈도우에서는 자동 업데이트를 지원하지 않습니다",
    ))
}

/// 이 프로세스가 끝난 뒤 `app`을 여는 도우미를 띄운다
#[cfg(unix)]
pub fn spawn_relaunch(app: &Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let argv = bt_core::update::relaunch_argv(std::process::id(), app);
    let (program, args) = argv.split_first().ok_or_else(|| std::io::Error::other("빈 명령"))?;
    std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        // 이 프로세스가 끝날 때 같은 그룹으로 함께 끝나지 않게
        .process_group(0)
        .spawn()
        .map(|_| ())
}

/// 주소를 기본 앱(브라우저)으로 연다. https 주소만 연다
pub fn open_url(url: &str) {
    if !url.starts_with("https://") || url.chars().any(char::is_control) {
        return;
    }
    // macOS는 전체 경로의 `open`, 그 밖에는 운영체제별 명령(`toggles::open_argv`, #1158)
    let Some(mut argv) =
        crate::toggles::open_argv(crate::toggles::OpenWhat::Url(url), crate::toggles::OpenerOs::current())
    else {
        return;
    };
    if cfg!(target_os = "macos") {
        argv[0] = "/usr/bin/open".into();
    }
    match std::process::Command::new(&argv[0]).args(&argv[1..]).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => log::warn!("주소를 열지 못했습니다: {e}"),
    }
}

// `/bin/sh`로 도는 가짜 brew를 쓰는 시험이라 유닉스에서만(#1145). brew는 macOS·리눅스의 것이다
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const FEED: &str = r#"{"tag_name":"v0.128.0","draft":false,"prerelease":false,
      "published_at":"2026-12-05T10:11:12Z",
      "html_url":"https://github.com/dj258255/kkaebi/releases/tag/v0.128.0",
      "assets":[{"name":"Kkaebi-0.128.0.dmg","size":9900000}]}"#;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bt-update-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// `/bin/sh`로 도는 가짜 brew: 부른 인자를 `calls.log`에 한 번에 한 줄씩 적는다. `fail_on`이 인자에 있으면 실패한다
    fn fake_brew(dir: &Path, fail_on: &str) -> PathBuf {
        let path = dir.join("brew");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{}/calls.log\"\ncase \"$*\" in *\"{fail_on}\"*) printf 'Error: 가짜 실패\\n' >&2; exit 1;; esac\nexit 0\n",
            dir.display()
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn calls(dir: &Path) -> Vec<String> {
        std::fs::read_to_string(dir.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn 상태는_파일로_왕복하고_없거나_망가지면_처음으로_돌아간다() {
        let d = tmpdir("state");
        let p = d.join("sub/update.json");
        assert_eq!(load_state(&p), UpdateState::default());
        let st = UpdateState {
            runs: 2,
            last_check: Some(5),
            skipped: Some("0.128.0".into()),
            asked: true,
        };
        save_state(&p, &st).unwrap();
        assert_eq!(load_state(&p), st);
        std::fs::write(&p, "깨짐").unwrap();
        assert_eq!(load_state(&p), UpdateState::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn brew_경로는_환경_변수가_먼저이고_있는_파일만_쓴다() {
        let has = |p: &Path| p == Path::new("/opt/homebrew/bin/brew") || p == Path::new("/x/brew");
        assert_eq!(find_brew(Some("/x/brew"), has), Some(PathBuf::from("/x/brew")));
        assert_eq!(
            find_brew(Some("/없음/brew"), has),
            None,
            "환경 변수가 있으면 그 길만 본다"
        );
        assert_eq!(find_brew(None, has), Some(PathBuf::from("/opt/homebrew/bin/brew")));
        let intel = |p: &Path| p == Path::new("/usr/local/bin/brew");
        assert_eq!(find_brew(None, intel), Some(PathBuf::from("/usr/local/bin/brew")));
        assert_eq!(find_brew(None, |_| false), None);
        assert_eq!(find_brew(Some(""), has), Some(PathBuf::from("/opt/homebrew/bin/brew")));
    }

    #[test]
    fn 설치_방법_환경_변수() {
        assert_eq!(method_from_env(Some("cask")), Some(InstallMethod::Cask));
        assert_eq!(method_from_env(Some("formula")), Some(InstallMethod::Formula));
        assert_eq!(method_from_env(Some("manual")), Some(InstallMethod::Manual));
        assert_eq!(method_from_env(Some("모름")), None);
        assert_eq!(method_from_env(None), None);
    }

    #[test]
    fn 응답_파일로_새_판을_찾는다() {
        let d = tmpdir("feed");
        let f = d.join("feed.json");
        std::fs::write(&f, FEED).unwrap();
        let src = f.to_str().unwrap();
        let exe = Path::new("/x/kkaebi");
        let found = check(Some(src), "0.127.2", None, false, None, None, exe)
            .unwrap()
            .unwrap();
        assert_eq!(found.0.version, "0.128.0");
        assert_eq!(found.0.size, Some(9_900_000));
        assert_eq!(found.1, InstallMethod::Manual, "brew가 없으면 직접 설치");
        // 같은 판·더 높은 판이면 새 판이 아니다
        assert_eq!(check(Some(src), "0.128.0", None, false, None, None, exe), Ok(None));
        assert_eq!(check(Some(src), "0.200.0", None, true, None, None, exe), Ok(None));
        // 건너뛴 판: 자동 확인은 거르고 수동 확인은 보인다
        assert_eq!(
            check(Some(src), "0.127.2", Some("0.128.0"), false, None, None, exe),
            Ok(None)
        );
        assert!(
            check(Some(src), "0.127.2", Some("0.128.0"), true, None, None, exe)
                .unwrap()
                .is_some()
        );
        // 정해 준 설치 방법이 이긴다
        let brew = Some(Path::new("/x/brew"));
        let forced = check(Some(src), "0.127.2", None, true, brew, Some(InstallMethod::Cask), exe);
        assert_eq!(forced.unwrap().unwrap().1, InstallMethod::Cask);
        // 정해 줘도 brew가 없으면 직접 설치
        let no_brew = check(Some(src), "0.127.2", None, true, None, Some(InstallMethod::Cask), exe);
        assert_eq!(no_brew.unwrap().unwrap().1, InstallMethod::Manual);
        // 없는 파일·망가진 파일은 이유와 함께 오류
        assert!(check(Some("/없는/파일.json"), "0.127.2", None, true, None, None, exe).is_err());
        std::fs::write(&f, "{").unwrap();
        assert!(check(Some(src), "0.127.2", None, true, None, None, exe).is_err());
        // 너무 큰 파일은 읽지 않는다
        std::fs::write(&f, "a".repeat(bt_core::update::FEED_MAX_BYTES + 1)).unwrap();
        assert!(fetch_feed(Some(src), "0.1.0").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 가짜_brew로_cask_설치는_update_다음_upgrade_cask를_부른다() {
        let d = tmpdir("cask");
        let brew = fake_brew(&d, "절대없는말");
        run_install(InstallMethod::Cask, &brew).unwrap();
        assert_eq!(calls(&d), ["update --quiet", "upgrade --cask kkaebi"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 가짜_brew로_formula_설치는_cask_옵션이_없다() {
        let d = tmpdir("formula");
        let brew = fake_brew(&d, "절대없는말");
        run_install(InstallMethod::Formula, &brew).unwrap();
        assert_eq!(calls(&d), ["update --quiet", "upgrade kkaebi"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 앞_명령이_실패하면_뒤는_돌리지_않고_이유_한_줄을_돌려준다() {
        let d = tmpdir("fail");
        let brew = fake_brew(&d, "update");
        let err = run_install(InstallMethod::Cask, &brew).unwrap_err();
        assert!(err.contains("가짜 실패"), "{err}");
        assert_eq!(calls(&d), ["update --quiet"], "upgrade는 돌리지 않는다");
        // 직접 설치는 brew를 부르지 않는다
        let d2 = tmpdir("manual");
        let brew2 = fake_brew(&d2, "절대없는말");
        assert!(run_install(InstallMethod::Manual, &brew2).is_err());
        assert!(calls(&d2).is_empty());
        // brew를 못 띄우면 이유
        assert!(run_install(InstallMethod::Cask, Path::new("/없는/brew")).is_err());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }
    #[test]
    fn 실패_까닭은_글자_없는_마지막_줄_대신_오류_줄을_쓴다() {
        // #1094: brew 출력의 마지막 줄이 `000`(curl HTTP 코드)이면 알림 창에 `000`만 떴다
        assert_eq!(one_line("Error: 받지 못했습니다\n000\n"), "Error: 받지 못했습니다");
        assert_eq!(one_line("==> Updating Homebrew...\n000\n"), "");
        assert_eq!(one_line("  \n---\n"), "");
        // 글자가 있는 마지막 줄은 지금처럼 그대로(무엇을 하면 되는지 알려 준다)
        let trust = "Error: Refusing to load cask dj258255/tap/kkaebi from untrusted tap dj258255/tap.\nRun `brew trust dj258255/tap` to trust it.\n";
        assert_eq!(one_line(trust), "Run `brew trust dj258255/tap` to trust it.");
        assert_eq!(one_line("설치하지 못했습니다\n"), "설치하지 못했습니다");
    }
}
