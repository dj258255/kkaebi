//! 로그인 셸 고르기(#1144). `$SHELL`이 있으면 그것. 없으면 Linux는 `/etc/passwd`의 내 줄에 적힌 셸, 그것도 없으면 `/bin/sh`.
//! macOS는 예전대로 `/bin/zsh`다(macOS 기본 셸). 컨테이너·CI·`env -i`로 띄운 앱처럼 `$SHELL`이 없는 곳에서
//! 없는 `/bin/zsh`를 띄우려다 탭이 바로 죽는 것을 막는다.

/// 로그인 셸 경로. `$SHELL` → (Linux) `/etc/passwd`의 내 셸 → 최후 수단.
/// 윈도우는 `%ComSpec%`(없으면 `cmd.exe`)다: PTY가 실제로 띄우는 기본 프로그램과 같게 해 셸 통합이 엉뚱한 셸을 짐작하지 않게 한다(#1151).
/// `$SHELL`은 보지 않는다(MSYS·Git Bash가 `/usr/bin/bash` 같은 윈도우 밖 경로로 채워 둔다)
#[cfg(not(windows))]
pub fn default_shell() -> String {
    pick(std::env::var("SHELL").ok(), passwd_shell(), FALLBACK)
}

#[cfg(windows)]
pub fn default_shell() -> String {
    std::env::var("ComSpec")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "cmd.exe".to_string())
}

#[cfg(target_os = "linux")]
const FALLBACK: &str = "/bin/sh";
#[cfg(all(not(target_os = "linux"), not(windows)))]
const FALLBACK: &str = "/bin/zsh";

/// 환경 변수 → passwd → 최후 수단 순서로 첫 비지 않은 값
#[cfg(any(not(windows), test))]
fn pick(env: Option<String>, passwd: Option<String>, fallback: &str) -> String {
    env.filter(|s| !s.is_empty())
        .or_else(|| passwd.filter(|s| !s.is_empty()))
        .unwrap_or_else(|| fallback.to_string())
}

#[cfg(target_os = "linux")]
fn passwd_shell() -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    // 안전한 길로 내 uid를 안다: 내 /proc/self 폴더의 주인이다
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let text = std::fs::read_to_string("/etc/passwd").ok()?;
    shell_for_uid(&text, uid).filter(|s| std::path::Path::new(s).is_file())
}

#[cfg(all(not(target_os = "linux"), not(windows)))]
fn passwd_shell() -> Option<String> {
    None
}

/// passwd 글(`이름:x:uid:gid:설명:홈:셸`)에서 `uid`의 셸. 줄이 깨졌거나 셸이 비면 건너뛴다
#[cfg(any(target_os = "linux", test))]
fn shell_for_uid(passwd: &str, uid: u32) -> Option<String> {
    passwd.lines().find_map(|line| {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() < 7 || f[2].parse::<u32>().ok()? != uid {
            return None;
        }
        Some(f[6].trim().to_string()).filter(|s| s.starts_with('/'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
        broken line\n\
        runner:x:1001:1001:,,,:/home/runner:/usr/bin/fish\n\
        nologin:x:65:65::/nonexistent:\n";

    #[test]
    fn finds_the_shell_of_the_uid() {
        assert_eq!(shell_for_uid(PASSWD, 0).as_deref(), Some("/bin/bash"));
        assert_eq!(shell_for_uid(PASSWD, 1001).as_deref(), Some("/usr/bin/fish"));
    }

    #[test]
    fn missing_uid_empty_shell_and_broken_lines_give_none() {
        assert_eq!(shell_for_uid(PASSWD, 42), None);
        assert_eq!(shell_for_uid(PASSWD, 65), None);
        assert_eq!(shell_for_uid("", 0), None);
    }

    #[test]
    fn env_beats_passwd_beats_fallback_and_empty_values_are_skipped() {
        let s = |x: &str| Some(x.to_string());
        assert_eq!(pick(s("/bin/zsh"), s("/bin/bash"), "/bin/sh"), "/bin/zsh");
        assert_eq!(pick(s(""), s("/bin/bash"), "/bin/sh"), "/bin/bash");
        assert_eq!(pick(None, None, "/bin/sh"), "/bin/sh");
        assert_eq!(pick(None, s(""), "/bin/sh"), "/bin/sh");
    }
}
