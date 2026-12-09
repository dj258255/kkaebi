# 넣어 둔 테마

[iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes)(MIT, `themes-LICENSE.txt`)의 `ghostty/` 폴더를 그대로 넣었습니다(릴리스 `release-20261204-190047-9ad0646`, 커밋 9ad0646, 1243개). Ghostty가 고정한 판과 같습니다(Ghostty #15503). 판을 올릴 때는 Ghostty `build.zig.zon`의 판을 따르고, GitHub 트리의 blob sha와 `git hash-object`로 폴더 전체를 대조합니다. 파일 이름이 테마 이름입니다(`theme = Dracula`). 다만 윈도우는 파일 이름에 `:`를 쓸 수 없어, 이름에 `:`가 든 테마(지금 셋)는 `%3A`로 적어 두고 `build.rs`가 묶을 때 `:`로 되돌립니다. 판을 올릴 때도 같게 바꿉니다(바꾼 파일은 이름만 다르고 내용은 원본 그대로라 blob sha 대조는 그대로 됩니다).

빌드할 때 `bt-core/build.rs`가 이 폴더를 실행 파일에 묶으므로 Ghostty를 깔지 않아도 됩니다. 사용자 테마 폴더(`~/.config/kkaebi/themes`)에 같은 이름이 있으면 그쪽이 이깁니다.
