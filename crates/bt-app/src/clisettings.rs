//! 설정 창이 부르는 명령줄 동작 `+settings-schema`, `+set-config`(#1080).
//! 창을 띄우지 않고 JSON을 찍거나 사용자 설정 파일을 고치고 끝난다. 글을 고치는 일은 `bt_core::config_edit`의 순수 함수가
//! 하고, 여기는 파일을 읽고 원자적으로 쓰는 일만 한다

use std::path::{Path, PathBuf};

use bt_core::config_edit;

/// 설정 파일에 적힌 `키 = 값` 줄들(`config-file`로 끌어온 파일 포함, 적힌 차례대로)
fn user_entries(path: &Path) -> Vec<(String, String)> {
    let (mut warnings, mut sources) = (Vec::new(), Vec::new());
    bt_core::config::read_entries(path, 0, &mut warnings, &mut sources)
        .into_iter()
        .map(|e| (e.key, e.value))
        .collect()
}

/// 설치된 고정폭 글꼴 집안 이름(`.`로 시작하는 시스템 숨김 글꼴은 뺌, 이름순, 대소문자 무시, 중복 없음)
fn mono_families(faces: &[bt_render::FaceEntry]) -> Vec<String> {
    let mut v: Vec<String> = faces
        .iter()
        .filter(|f| f.monospaced)
        .map(|f| f.family.clone())
        .collect();
    v.sort_by_key(|f| f.to_lowercase());
    v.dedup();
    v
}

/// 한글을 가진 설치된 글꼴 집안 이름(고정폭·비례폭 모두, `.`로 시작하는 숨김 글꼴은 뺌, 이름순, 대소문자 무시, 중복 없음)
fn hangul_families(mut v: Vec<String>) -> Vec<String> {
    v.retain(|f| !f.starts_with('.'));
    v.sort_by_key(|f| f.to_lowercase());
    v.dedup_by_key(|f| f.to_lowercase());
    v
}

/// 쓸 수 있는 테마 이름: 넣어 둔 것과 사용자 테마 폴더의 파일(이름순, 대소문자 무시, 중복 없음)
fn theme_names(user_dirs: &[PathBuf]) -> Vec<String> {
    let mut v: Vec<String> = bt_core::config::bundled_theme_names().map(str::to_string).collect();
    for d in user_dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && e.path().is_file() {
                v.push(name);
            }
        }
    }
    v.sort_by_key(|f| f.to_lowercase());
    v.dedup();
    v
}

/// 테마 이름의 파일 글: 사용자 테마 폴더가 먼저, 없으면 넣어 둔 것(색 미리보기용, #1106)
fn theme_file_text(name: &str, user_dirs: &[PathBuf]) -> Option<String> {
    if name.contains('/') || name.contains("..") {
        return None;
    }
    user_dirs
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join(name)).ok())
        .or_else(|| bt_core::config::bundled_theme_text(name).map(str::to_string))
}

/// `+settings-schema`가 찍을 JSON 글(한 줄 끝에 줄바꿈)
pub fn schema_text(
    config_path: &Path,
    faces: &[bt_render::FaceEntry],
    hangul: &[String],
    theme_dirs: &[PathBuf],
) -> String {
    let v = bt_core::settings_schema::schema_json(
        config_path,
        &user_entries(config_path),
        &mono_families(faces),
        &hangul_families(hangul.to_vec()),
        &theme_names(theme_dirs),
        &|name| theme_file_text(name, theme_dirs),
    );
    format!("{v}\n")
}

/// 글을 같은 폴더의 임시 파일에 쓰고 이름을 바꿔 덮는다(중간에 끊겨도 반쪽 파일이 남지 않게).
/// 원래 파일의 권한을 지키고, 심볼릭 링크면 가리키는 파일을 고친다
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = target.parent().unwrap_or(Path::new("."));
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.kkaebi-tmp-{}", std::process::id()));
    let result = (|| {
        std::fs::write(&tmp, text)?;
        if let Ok(meta) = std::fs::metadata(&target) {
            std::fs::set_permissions(&tmp, meta.permissions())?;
        }
        std::fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// `+set-config <키> <값>`: 해석기로 검사한 뒤 설정 파일을 고친다. 파일이 없으면 만든다
pub fn set_config(path: &Path, key: &str, value: &str) -> Result<(), String> {
    // 한글 글꼴은 `font-codepoint-map` 한 줄(한글 범위)만 다룬다. 빈 값은 "자동"이라 그 줄을 지운다
    if key == config_edit::HANGUL_KEY {
        return set_hangul_font(path, value);
    }
    config_edit::check_value(key, value)?;
    let old = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("설정 폴더를 만들지 못했습니다: {e}"))?;
            }
            crate::cliact::NEW_CONFIG_HEADER.to_string()
        }
        Err(e) => return Err(format!("설정 파일을 읽지 못했습니다: {e}")),
    };
    write_atomic(path, &config_edit::set_key(&old, key, value)).map_err(|e| format!("설정 파일을 쓰지 못했습니다: {e}"))
}

/// `+set-config font-codepoint-map <글꼴>`: 한글 범위 줄만 고친다(다른 `font-codepoint-map` 줄은 그대로, #1113)
fn set_hangul_font(path: &Path, family: &str) -> Result<(), String> {
    if family.trim().is_empty() {
        return reset_config(path, config_edit::HANGUL_KEY);
    }
    config_edit::check_hangul_font(family)?;
    let old = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("설정 폴더를 만들지 못했습니다: {e}"))?;
            }
            crate::cliact::NEW_CONFIG_HEADER.to_string()
        }
        Err(e) => return Err(format!("설정 파일을 읽지 못했습니다: {e}")),
    };
    write_atomic(path, &config_edit::set_hangul_font(&old, family))
        .map_err(|e| format!("설정 파일을 쓰지 못했습니다: {e}"))
}

/// `+set-config --reset <키>`: 그 키의 줄을 모두 지운다. 파일이 없거나 그 키가 없으면 아무것도 하지 않는다.
/// `font-codepoint-map`은 설정 창의 한글 범위 줄만 지운다(손으로 적은 다른 줄은 둠)
pub fn reset_config(path: &Path, key: &str) -> Result<(), String> {
    config_edit::check_text_safe(key, "")?;
    let old = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("설정 파일을 읽지 못했습니다: {e}")),
    };
    let new = if key == config_edit::HANGUL_KEY {
        config_edit::reset_hangul_font(&old)
    } else {
        config_edit::reset_key(&old, key)
    };
    if new == old {
        return Ok(());
    }
    write_atomic(path, &new).map_err(|e| format!("설정 파일을 쓰지 못했습니다: {e}"))
}

/// 설정 창 목록(`settings_schema::GROUPS`)에 있는 키인가
fn in_schema(key: &str) -> bool {
    bt_core::settings_schema::GROUPS
        .iter()
        .flat_map(|g| g.items)
        .any(|i| i.key == key)
}

/// `+set-config`의 인자를 읽어 실행한다. 실패는 한국어 한 줄
pub fn run_set_config(path: &Path, args: &[String]) -> Result<(), String> {
    // 설정 창에 있는 키만 고친다. keybind·palette처럼 여러 줄이 쌓이는 키를 이 길로 고치면 앞 줄이 사라진다
    if let Some(key) = args.iter().find(|a| !a.starts_with("--")) {
        if !in_schema(key) {
            return Err(format!(
                "설정 창에 있는 키만 이 명령으로 고칩니다(나머지는 설정 파일에서): {key}"
            ));
        }
    }
    match args {
        [flag, key] if flag == "--reset" => reset_config(path, key),
        [key, value] if !key.starts_with("--") => set_config(path, key, value),
        _ => Err("사용법: kkaebi +set-config <키> <값> | kkaebi +set-config --reset <키>".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bt-clisettings-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn 파일이_없으면_폴더째_만들고_한_줄을_쓴다() {
        let d = tmpdir("new");
        let p = d.join("kkaebi/config");
        run_set_config(&p, &s(&["font-size", "15"])).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.starts_with('#') && t.ends_with("font-size = 15\n"), "{t:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 고친_뒤_다른_줄은_그대로고_해석기가_새_값을_읽는다() {
        let d = tmpdir("edit");
        let p = d.join("config");
        let before = "# 내 설정\n\ntheme = Nord\nfont-size = 12\n# font-size = 99\nkeybind = a=b\n";
        std::fs::write(&p, before).unwrap();
        run_set_config(&p, &s(&["font-size", "16"])).unwrap();
        let after = std::fs::read_to_string(&p).unwrap();
        assert_eq!(after, before.replace("font-size = 12", "font-size = 16"));
        let entries = user_entries(&p);
        assert!(entries.contains(&("font-size".into(), "16".into())));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 틀린_값과_모르는_키와_줄바꿈은_파일을_건드리지_않는다() {
        let d = tmpdir("bad");
        let p = d.join("config");
        let before = "font-size = 12\n";
        std::fs::write(&p, before).unwrap();
        for args in [
            s(&["font-size", "abc"]),
            s(&["no-such-key", "1"]),
            s(&["font-size", "13\nkeybind = x=y"]),
            s(&["font-size"]),
            s(&["--reset"]),
            s(&["--reset", "bad\nkey"]),
        ] {
            assert!(run_set_config(&p, &args).is_err(), "{args:?}");
            assert_eq!(std::fs::read_to_string(&p).unwrap(), before, "{args:?}");
        }
        // 없는 파일은 거부된 값으로 만들어지지도 않는다
        let q = d.join("none/config");
        assert!(run_set_config(&q, &s(&["font-size", "abc"])).is_err());
        assert!(!q.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 설정_창에_없는_키는_쌓인_줄을_지우지_않게_거부한다() {
        // keybind·palette처럼 여러 줄이 쌓이는 키를 마지막 줄 규칙으로 고치면 앞 줄이 모두 사라진다
        let d = tmpdir("listkey");
        let p = d.join("config");
        let before = "keybind = super+t=new_tab\nkeybind = super+w=close_surface\npalette = 0=#000000\n";
        std::fs::write(&p, before).unwrap();
        for args in [
            s(&["keybind", "super+d=new_split:right"]),
            s(&["palette", "1=#ff0000"]),
            s(&["--reset", "keybind"]),
        ] {
            assert!(run_set_config(&p, &args).is_err(), "{args:?}");
            assert_eq!(std::fs::read_to_string(&p).unwrap(), before, "{args:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 초기화는_줄을_지우고_없는_파일은_만들지_않는다() {
        let d = tmpdir("reset");
        let p = d.join("config");
        std::fs::write(&p, "a = 1\nfont-size = 12\n# font-size = 3\nfont-size = 14\n").ok();
        std::fs::write(&p, "theme = Nord\nfont-size = 12\n# font-size = 3\nfont-size = 14\n").unwrap();
        run_set_config(&p, &s(&["--reset", "font-size"])).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "theme = Nord\n# font-size = 3\n");
        let q = d.join("none");
        run_set_config(&q, &s(&["--reset", "font-size"])).unwrap();
        assert!(!q.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn 권한을_지키고_임시_파일을_남기지_않는다() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmpdir("perm");
        let p = d.join("config");
        std::fs::write(&p, "font-size = 12\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        run_set_config(&p, &s(&["font-size", "13"])).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let names: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn 심볼릭_링크는_링크_대신_가리키는_파일을_고친다() {
        let d = tmpdir("link");
        let real = d.join("real");
        std::fs::write(&real, "font-size = 12\n").unwrap();
        let link = d.join("config");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        run_set_config(&link, &s(&["font-size", "13"])).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "font-size = 13\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 스키마의_config_path와_값은_그_파일에서_온다() {
        let d = tmpdir("schema");
        let p = d.join("config");
        std::fs::write(&p, "font-size = 17\n").unwrap();
        let t = schema_text(&p, &[], &[], &[]);
        let v: serde_json::Value = serde_json::from_str(&t).unwrap();
        assert_eq!(v["config_path"], p.to_string_lossy().as_ref());
        let size = v["groups"][0]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["key"] == "font-size")
            .unwrap();
        assert_eq!(
            (size["value"].as_str(), size["set"].as_bool()),
            (Some("17"), Some(true))
        );
        assert!(t.ends_with('\n') && t.matches('\n').count() == 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #1141: 짝 테마(`light:A,dark:B`)는 쉼표·콜론째 한 줄로 적히고, 이름에 콜론이 든 테마도 깨지지 않는다
    #[test]
    fn 짝_테마는_쉼표와_콜론째_적히고_해석기가_짝으로_읽는다() {
        let d = tmpdir("pair");
        let p = d.join("config");
        std::fs::write(&p, "# 내 설정\ntheme = Nord\nfont-size = 12\n").unwrap();
        for v in [
            "light:Nord,dark:Dracula",
            "light:Analog Heartbeat: Phosphor,dark:Neon Raincheck: After Hours",
            "Analog Heartbeat: Phosphor",
        ] {
            run_set_config(&p, &s(&["theme", v])).unwrap();
            assert_eq!(
                std::fs::read_to_string(&p).unwrap(),
                format!("# 내 설정\ntheme = {v}\nfont-size = 12\n")
            );
            let split = v.starts_with("light:");
            let cfg = bt_core::Config::from_text(&std::fs::read_to_string(&p).unwrap(), true);
            assert_eq!(cfg.theme_split, split, "{v}");
            let t = schema_text(&p, &[], &[], &[]);
            let sv: serde_json::Value = serde_json::from_str(&t).unwrap();
            let theme = sv["groups"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|g| g["items"].as_array().unwrap())
                .find(|i| i["key"] == "theme")
                .unwrap();
            assert_eq!((theme["value"].as_str(), theme["set"].as_bool()), (Some(v), Some(true)));
        }
        // 짝 테마를 단일로 되돌려도 다른 줄은 그대로
        run_set_config(&p, &s(&["theme", "Nord"])).unwrap();
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "# 내 설정\ntheme = Nord\nfont-size = 12\n"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #1113: 한글 글꼴 고르기는 font-codepoint-map 한 줄(한글 범위)만 다룬다
    #[test]
    fn 한글_글꼴은_표시_줄만_고치고_다른_줄은_그대로다() {
        let d = tmpdir("hangul");
        let p = d.join("config");
        let before = "# 내 설정\nfont-family = Menlo\nfont-family = D2Coding\nfont-codepoint-map = U+E0A0-U+E0B3=Symbols Nerd Font Mono\ntheme = Nord\n";
        std::fs::write(&p, before).unwrap();
        run_set_config(&p, &s(&["font-codepoint-map", "Pretendard"])).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.starts_with(before), "{t:?}");
        assert!(
            t.ends_with("=Pretendard\n") && t.lines().count() == before.lines().count() + 1,
            "{t:?}"
        );
        // 해석기가 읽으면 한글이 그 글꼴로 가고 사용자가 적은 글꼴 줄도 그대로 산다
        let c = bt_core::Config::from_text(&t, true);
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        assert_eq!(c.font_family, ["Menlo", "D2Coding"]);
        assert!(
            c.font_codepoint_map
                .iter()
                .any(|m| m.family == "Pretendard" && (m.start..=m.end).contains(&0xAC00))
        );
        assert!(
            c.font_codepoint_map
                .iter()
                .any(|m| m.family == "Symbols Nerd Font Mono")
        );
        // 다른 글꼴로 바꾸면 줄 수는 그대로
        run_set_config(&p, &s(&["font-codepoint-map", "Noto Sans KR"])).unwrap();
        let t2 = std::fs::read_to_string(&p).unwrap();
        assert_eq!(t2, t.replace("=Pretendard\n", "=Noto Sans KR\n"));
        // 자동(빈 값)과 --reset은 그 줄만 지운다
        run_set_config(&p, &s(&["font-codepoint-map", ""])).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
        run_set_config(&p, &s(&["font-codepoint-map", "Pretendard"])).unwrap();
        run_set_config(&p, &s(&["--reset", "font-codepoint-map"])).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
        // 줄이 없을 때의 --reset은 파일을 건드리지 않는다
        let q = d.join("none");
        run_set_config(&q, &s(&["--reset", "font-codepoint-map"])).unwrap();
        assert!(!q.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 한글_글꼴에_줄바꿈이_든_값은_파일을_건드리지_않는다() {
        let d = tmpdir("hangul-bad");
        let p = d.join("config");
        let before = "font-size = 12\n";
        std::fs::write(&p, before).unwrap();
        for v in ["Pretendard\nkeybind = x=y", "A\rB"] {
            assert!(run_set_config(&p, &s(&["font-codepoint-map", v])).is_err(), "{v:?}");
            assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 한글_글꼴_목록은_이름순으로_중복_없이_숨김은_뺀다() {
        let v = hangul_families(vec![
            "Noto Sans KR".into(),
            ".SF NS".into(),
            "apple SD Gothic Neo".into(),
            "Noto Sans KR".into(),
        ]);
        assert_eq!(v, ["apple SD Gothic Neo", "Noto Sans KR"]);
    }

    #[test]
    fn 글꼴_목록은_고정폭만_이름순으로_중복_없이() {
        let f = |fam: &str, mono: bool| bt_render::FaceEntry {
            family: fam.into(),
            name: fam.into(),
            monospaced: mono,
            bold: false,
            italic: false,
        };
        let v = mono_families(&[
            f("menlo", true),
            f("Arial", false),
            f("Courier", true),
            f("menlo", true),
        ]);
        assert_eq!(v, ["Courier", "menlo"]);
    }
}
