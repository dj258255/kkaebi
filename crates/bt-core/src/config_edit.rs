//! 사용자 설정 파일의 글을 키 하나만 고치는 순수 함수(#1080). 설정 창이 `kkaebi +set-config`로 부른다.
//! 주석·빈 줄·다른 키의 글과 순서는 한 글자도 바꾸지 않는다. 파일 입출력은 부르는 쪽(bt-app)이 맡는다

/// 여러 줄을 쌓아 목록이 되는 키. 앞 줄을 지우면 사용자가 적은 대체 목록이 사라지므로 첫 줄(주 글꼴)만 바꾼다
const LIST_KEYS: &[&str] = &["font-family"];

/// `키 = 값` 줄인가(주석·빈 줄이 아니고, 첫 `=` 앞이 키와 같다). 설정 로더(`read_entries`)와 같은 규칙
fn is_key_line(line: &str, key: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || t.starts_with('#') {
        return false;
    }
    t.split_once('=').is_some_and(|(k, _)| k.trim() == key)
}

/// 줄 끝의 줄바꿈 글(`\n`, `\r\n`, 없으면 빈 글)
fn line_ending(line: &str) -> &str {
    if line.ends_with("\r\n") {
        "\r\n"
    } else if line.ends_with('\n') {
        "\n"
    } else {
        ""
    }
}

/// 값을 설정 파일에 넣어도 되는지 본다: 줄바꿈·제어 문자가 있으면 거부(줄을 끼워 넣는 길을 막는다)
pub fn check_text_safe(key: &str, value: &str) -> Result<(), String> {
    if key.is_empty() || key.starts_with('#') || key.chars().any(|c| c.is_whitespace() || c == '=' || c.is_control()) {
        return Err(format!("키 이름이 올바르지 않습니다: {key}"));
    }
    if value.chars().any(char::is_control) {
        return Err("값에 줄바꿈이나 제어 문자를 넣을 수 없습니다".into());
    }
    Ok(())
}

/// 키와 값을 깨비의 설정 해석기로 검사한다. 모르는 키나 읽지 못하는 값이면 한국어 이유를 돌려준다.
/// `config-file`은 다른 파일을 끌어오는 키라 설정 창이 고치지 않는다
pub fn check_value(key: &str, value: &str) -> Result<(), String> {
    check_text_safe(key, value)?;
    if key == "config-file" {
        return Err("config-file은 이 길로 고치지 않습니다".into());
    }
    let cfg = crate::Config::from_text(&format!("{key} = {}\n", value.trim()), true);
    match cfg.warnings.first() {
        None => Ok(()),
        Some(w) => {
            // `<글>:1: ` 앞붙이를 떼고 이유만 남긴다
            let msg = w.strip_prefix("<글>:1: ").unwrap_or(w);
            Err(msg.to_string())
        }
    }
}

/// `키 = 값`을 반영한다. 같은 키가 여러 줄이면 마지막 줄을 고치고 앞 줄은 지운다(마지막이 이기는 문법이라 화면과 파일이 같게).
/// `font-family`처럼 쌓는 키는 첫 줄만 고치고 나머지는 둔다. 없으면 끝에 줄을 더한다(끝 줄바꿈 보장)
pub fn set_key(text: &str, key: &str, value: &str) -> String {
    let value = value.trim();
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let hits: Vec<usize> = (0..lines.len()).filter(|&i| is_key_line(lines[i], key)).collect();
    let list = LIST_KEYS.contains(&key);
    let Some(&target) = (if list { hits.first() } else { hits.last() }) else {
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{key} = {value}\n"));
        return out;
    };
    let mut out = String::with_capacity(text.len() + value.len());
    for (i, l) in lines.iter().enumerate() {
        if i == target {
            out.push_str(&format!("{key} = {value}{}", line_ending(l)));
        } else if hits.contains(&i) && !list {
            // 앞 줄은 지운다
        } else {
            out.push_str(l);
        }
    }
    out
}

/// 그 키의 줄을 모두 지워 기본값으로 돌린다. 주석 처리된 줄은 건드리지 않는다
pub fn reset_key(text: &str, key: &str) -> String {
    text.split_inclusive('\n').filter(|l| !is_key_line(l, key)).collect()
}

/// 설정 창의 "한글 글꼴"이 쓰는 키. Ghostty에 있는 `font-codepoint-map`을 그대로 쓰고 새 키를 만들지 않는다
pub const HANGUL_KEY: &str = "font-codepoint-map";

/// "한글 글꼴"이 적는 줄의 글자 범위: 한글 자모(U+1100), 호환 자모(U+3130), 확장 A(U+A960), 음절과 확장 B(U+AC00~U+D7FF).
/// 이 범위 묶음과 정확히 같은 줄만 설정 창의 줄로 본다(사용자가 손으로 적은 다른 `font-codepoint-map` 줄은 건드리지 않는다)
const HANGUL_RANGES: [(u32, u32); 4] = [(0x1100, 0x11FF), (0x3130, 0x318F), (0xA960, 0xA97F), (0xAC00, 0xD7FF)];

/// `font-codepoint-map`의 값(`U+…=글꼴`)이 설정 창이 적은 한글 줄이면 그 글꼴 이름
pub fn hangul_family(value: &str) -> Option<String> {
    let list = crate::config::parse_codepoint_map(value)?;
    let mut ranges: Vec<(u32, u32)> = list.iter().map(|m| (m.start, m.end)).collect();
    ranges.sort_unstable();
    ranges.dedup();
    (ranges == HANGUL_RANGES && list.iter().all(|m| m.family == list[0].family)).then(|| list[0].family.clone())
}

/// 그 줄이 설정 창의 한글 글꼴 줄인가
fn is_hangul_line(line: &str) -> bool {
    is_key_line(line, HANGUL_KEY)
        && line
            .split_once('=')
            .is_some_and(|(_, v)| hangul_family(v.trim()).is_some())
}

/// 한글 글꼴 이름을 설정 파일에 넣어도 되는지 본다(비면 안 되고 줄바꿈·제어 문자는 거부)
pub fn check_hangul_font(family: &str) -> Result<(), String> {
    check_text_safe(HANGUL_KEY, family)?;
    if family.trim().is_empty() {
        return Err("한글 글꼴 이름이 비어 있습니다".into());
    }
    Ok(())
}

/// 한글 글꼴 줄을 `family`로 맞춘다. 이미 있으면 마지막 줄을 고치고 앞의 한글 줄은 지운다(마지막이 이기는 문법이라 화면과 파일이 같게).
/// 없으면 끝에 더한다. 한글 줄이 아닌 `font-codepoint-map`·`font-family` 줄과 주석은 그대로다
pub fn set_hangul_font(text: &str, family: &str) -> String {
    let line = format!(
        "{HANGUL_KEY} = U+1100-U+11FF,U+3130-U+318F,U+A960-U+A97F,U+AC00-U+D7FF={}",
        family.trim()
    );
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let hits: Vec<usize> = (0..lines.len()).filter(|&i| is_hangul_line(lines[i])).collect();
    let Some(&last) = hits.last() else {
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&line);
        out.push('\n');
        return out;
    };
    let mut out = String::with_capacity(text.len() + line.len());
    for (i, l) in lines.iter().enumerate() {
        if i == last {
            out.push_str(&format!("{line}{}", line_ending(l)));
        } else if !hits.contains(&i) {
            out.push_str(l);
        }
    }
    out
}

/// 한글 글꼴 줄만 모두 지워 "자동"으로 돌린다
pub fn reset_hangul_font(text: &str) -> String {
    text.split_inclusive('\n').filter(|l| !is_hangul_line(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // MARK: 한글 글꼴(#1113)

    const LINE: &str = "font-codepoint-map = U+1100-U+11FF,U+3130-U+318F,U+A960-U+A97F,U+AC00-U+D7FF=Pretendard\n";

    #[test]
    fn 한글_글꼴_줄은_범위로_알아본다() {
        assert_eq!(
            hangul_family(LINE["font-codepoint-map = ".len()..].trim_end()).as_deref(),
            Some("Pretendard")
        );
        // 공백·범위 차례가 달라도 같은 범위 묶음이면 우리 줄이다
        assert_eq!(
            hangul_family("U+AC00-U+D7FF , U+A960-U+A97F,U+3130-U+318F,U+1100-U+11FF = Noto Sans KR").as_deref(),
            Some("Noto Sans KR")
        );
        // 손으로 적은 다른 줄은 우리 줄이 아니다: 일부 범위, 다른 범위, 한글 한 글자
        for other in [
            "U+AC00-U+D7FF=Menlo",
            "U+3000-U+9FFF=Noto Sans CJK KR",
            "U+AC00=Menlo",
            "U+E0A0=Symbols Nerd Font Mono",
        ] {
            assert_eq!(hangul_family(other), None, "{other}");
        }
    }

    #[test]
    fn 한글_글꼴을_고르면_그_줄만_더하고_다른_줄은_그대로다() {
        let before = "# 내 설정\nfont-family = Menlo\nfont-family = D2Coding\nfont-codepoint-map = U+E0A0-U+E0B3=Symbols Nerd Font Mono\ntheme = Nord\n";
        let after = set_hangul_font(before, "Pretendard");
        assert_eq!(after, format!("{before}{LINE}"));
        // 끝 줄바꿈이 없어도 줄이 붙지 않는다
        assert_eq!(set_hangul_font("a = 1", "Pretendard"), format!("a = 1\n{LINE}"));
        assert_eq!(set_hangul_font("", "Pretendard"), LINE);
    }

    #[test]
    fn 한글_글꼴을_바꾸면_우리_줄만_고친다() {
        let mine =
            |f: &str| format!("font-codepoint-map = U+1100-U+11FF,U+3130-U+318F,U+A960-U+A97F,U+AC00-U+D7FF={f}\n");
        let before = format!(
            "font-codepoint-map = U+E0A0=Menlo\n{}font-family = A\nfont-family = B\n{}theme = X\n",
            mine("Old"),
            mine("Older")
        );
        // 마지막 우리 줄을 고치고 앞의 우리 줄은 지운다(마지막이 이기는 문법과 화면이 같게). 손으로 적은 줄과 font-family는 그대로
        assert_eq!(
            set_hangul_font(&before, "Noto Sans KR"),
            format!(
                "font-codepoint-map = U+E0A0=Menlo\nfont-family = A\nfont-family = B\n{}theme = X\n",
                mine("Noto Sans KR")
            )
        );
    }

    #[test]
    fn 자동으로_되돌리면_우리_줄만_지운다() {
        let before = format!(
            "font-codepoint-map = U+AC00-U+D7FF=Menlo\n{LINE}# font-codepoint-map = x\nfont-codepoint-map = U+E0A0=Menlo\nfont-family = A\n"
        );
        assert_eq!(
            reset_hangul_font(&before),
            "font-codepoint-map = U+AC00-U+D7FF=Menlo\n# font-codepoint-map = x\nfont-codepoint-map = U+E0A0=Menlo\nfont-family = A\n"
        );
        assert_eq!(reset_hangul_font("a = 1\n"), "a = 1\n");
    }

    #[test]
    fn 한글_글꼴_줄을_해석기가_읽고_한글이_그_글꼴로_간다() {
        let c = crate::Config::from_text(&set_hangul_font("", "Pretendard"), true);
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let family_of = |ch: char| {
            c.font_codepoint_map
                .iter()
                .rev()
                .find(|m| (m.start..=m.end).contains(&(ch as u32)))
                .map(|m| m.family.as_str())
        };
        // 음절·자모·호환 자모·확장 A·확장 B는 그 글꼴로, 영문·한자는 건드리지 않는다
        for ch in ['가', '힣', 'ᄀ', 'ㄱ', 'ꥠ', 'ힰ'] {
            assert_eq!(family_of(ch), Some("Pretendard"), "{ch}");
        }
        for ch in ['a', '水', '\u{1F600}'] {
            assert_eq!(family_of(ch), None, "{ch}");
        }
    }

    #[test]
    fn 글꼴_이름에_줄바꿈이나_빈_값은_거부한다() {
        assert!(check_hangul_font("Pretendard").is_ok());
        assert!(check_hangul_font("Pretendard\nkeybind = a=b").is_err());
        assert!(check_hangul_font("   ").is_err());
    }

    #[test]
    fn 없는_키는_끝에_줄을_더한다() {
        assert_eq!(set_key("a = 1\n", "font-size", "14"), "a = 1\nfont-size = 14\n");
        assert_eq!(set_key("", "font-size", "14"), "font-size = 14\n");
    }

    #[test]
    fn 끝_줄바꿈이_없으면_보태고_더한다() {
        assert_eq!(set_key("a = 1", "b", "2"), "a = 1\nb = 2\n");
    }

    #[test]
    fn 있는_키는_그_줄만_고치고_나머지는_그대로() {
        let t = "# 머리말\n\nfont-size = 12\n  # 들여쓴 주석\ntheme = X\n";
        assert_eq!(
            set_key(t, "font-size", "15"),
            "# 머리말\n\nfont-size = 15\n  # 들여쓴 주석\ntheme = X\n"
        );
    }

    #[test]
    fn 같은_키가_여러_줄이면_마지막을_고치고_앞은_지운다() {
        let t = "font-size = 1\n# c\nfont-size=2\nx = y\nfont-size = 3\nz = w\n";
        assert_eq!(set_key(t, "font-size", "9"), "# c\nx = y\nfont-size = 9\nz = w\n");
    }

    #[test]
    fn 주석_처리된_키는_건드리지_않고_끝에_더한다() {
        let t = "# font-size = 12\n";
        assert_eq!(set_key(t, "font-size", "15"), "# font-size = 12\nfont-size = 15\n");
    }

    #[test]
    fn 키_이름이_앞부분만_같으면_다른_키다() {
        let t = "font-size-adjust = 1\n";
        assert_eq!(set_key(t, "font-size", "15"), "font-size-adjust = 1\nfont-size = 15\n");
        assert_eq!(reset_key(t, "font-size"), t);
    }

    #[test]
    fn 줄바꿈_모양과_끝_줄_없음을_지킨다() {
        assert_eq!(
            set_key("a = 1\r\nfont-size = 2\r\nb = 3\r\n", "font-size", "7"),
            "a = 1\r\nfont-size = 7\r\nb = 3\r\n"
        );
        assert_eq!(
            set_key("a = 1\nfont-size = 2", "font-size", "7"),
            "a = 1\nfont-size = 7"
        );
    }

    #[test]
    fn 글꼴_집안은_첫_줄만_고치고_대체_목록은_둔다() {
        let t = "font-family = A\nfont-family = B\nfont-family = C\n";
        assert_eq!(
            set_key(t, "font-family", "Z"),
            "font-family = Z\nfont-family = B\nfont-family = C\n"
        );
    }

    #[test]
    fn 초기화는_그_키의_줄을_모두_지운다() {
        let t = "# font-size = 9\nfont-size = 1\nx = y\nfont-size = 2\n";
        assert_eq!(reset_key(t, "font-size"), "# font-size = 9\nx = y\n");
        assert_eq!(reset_key("x = y\n", "font-size"), "x = y\n");
    }

    #[test]
    fn 값의_앞뒤_공백은_다듬는다() {
        assert_eq!(set_key("", "theme", "  Nord  "), "theme = Nord\n");
    }

    #[test]
    fn 줄바꿈과_제어_문자가_든_값은_거부한다() {
        assert!(check_value("font-size", "13\nkeybind = a=b").is_err());
        assert!(check_value("font-size", "13\r").is_err());
        assert!(check_value("theme", "a\u{1b}b").is_err());
        assert!(check_value("font\nsize", "13").is_err());
        assert!(check_value("", "13").is_err());
    }

    #[test]
    fn 해석기가_받는_값만_통과한다() {
        assert!(check_value("font-size", "14").is_ok());
        assert!(check_value("cursor-style", "bar").is_ok());
        assert!(check_value("font-size", "abc").is_err());
        assert!(check_value("font-size", "9999").is_err());
        assert!(check_value("cursor-style", "triangle").is_err());
        assert!(check_value("no-such-key", "1").is_err());
        assert!(check_value("config-file", "/etc/passwd").is_err());
    }
}
