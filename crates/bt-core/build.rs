//! assets/themes의 테마 파일들을 실행 파일에 묶는다(Ghostty를 깔지 않아도 테마를 쓰게, #33)

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/themes");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default();
    // 윈도우는 파일 이름에 `:`를 쓸 수 없어 Ghostty 테마 이름의 `:`를 `%3A`로 적어 둔다(#1145). 이름은 되돌려 묶는다
    let mut named: Vec<(String, std::path::PathBuf)> = entries
        .into_iter()
        .filter_map(|p| {
            let file = p.file_name()?.to_str()?;
            (!file.starts_with('.')).then(|| (theme_name(file), p.clone()))
        })
        .collect();
    named.sort();
    let mut out = String::from(
        "/// (테마 이름, 내용). build.rs가 assets/themes에서 만든다\npub static BUNDLED_THEMES: &[(&str, &str)] = &[\n",
    );
    for (name, p) in named {
        let path = p.canonicalize().unwrap_or(p.clone());
        writeln!(out, "    ({name:?}, include_str!({:?})),", path.display().to_string()).unwrap();
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("themes.rs");
    std::fs::write(dest, out).unwrap();
}

/// 파일 이름을 테마 이름으로: `%3A`를 `:`로 되돌린다(윈도우에서 쓸 수 없는 글자)
fn theme_name(file: &str) -> String {
    file.replace("%3A", ":")
}
