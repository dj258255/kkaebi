#!/bin/bash
# 리눅스 묶음을 만든다(#1156): release 빌드 → dist/kkaebi-<판>-linux-x86_64.tar.gz와 .sha256.
# 실행에 필요한 자원(셸 통합·테마·글꼴)은 실행 파일 안에 들어 있어(ADR-123) 묶음에는 실행 파일, 데스크톱 파일, 아이콘, 라이선스, 설치 안내만 든다.
# 시스템에 설치하지는 않는다(안내 assets/linux/INSTALL.txt).
#   scripts/package-linux.sh
#   KK_SKIP_BUILD=1 scripts/package-linux.sh    이미 만든 target/release의 kkaebi·btctl을 쓴다
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -s)" = Linux ] || { echo "리눅스에서만 돕니다(uname: $(uname -s))" >&2; exit 2; }
[ "$(uname -m)" = x86_64 ] || { echo "x86_64에서만 돕니다(uname -m: $(uname -m))" >&2; exit 2; }

VERSION=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')
[ -n "$VERSION" ] || { echo "판을 읽지 못했습니다" >&2; exit 1; }
if [ "${KK_SKIP_BUILD:-0}" != 1 ]; then
  cargo build --release --locked -p bt-app -p bt-ctl
fi
for f in target/release/kkaebi target/release/btctl; do
  [ -x "$f" ] || { echo "실행 파일이 없습니다: $f" >&2; exit 1; }
done

NAME="kkaebi-$VERSION-linux-x86_64"
STAGE="dist/$NAME"
rm -rf "$STAGE" "dist/$NAME.tar.gz" "dist/$NAME.tar.gz.sha256"
mkdir -p "$STAGE/bin" "$STAGE/share/applications" "$STAGE/share/icons/hicolor/512x512/apps" "$STAGE/licenses"
install -m 755 target/release/kkaebi target/release/btctl "$STAGE/bin/"
install -m 644 assets/linux/kkaebi.desktop "$STAGE/share/applications/"
install -m 644 assets/icon/kkaebi-512.png "$STAGE/share/icons/hicolor/512x512/apps/kkaebi.png"
install -m 644 LICENSE "$STAGE/LICENSE"
install -m 644 assets/linux/INSTALL.txt "$STAGE/README.txt"
# 실행 파일에 묶인 글꼴·테마의 라이선스
install -m 644 assets/fonts/JetBrainsMono-OFL.txt assets/fonts/SymbolsNerdFont-LICENSE.txt assets/themes-LICENSE.txt "$STAGE/licenses/"

# 같은 입력이면 같은 묶음이 나오게 이름 순서·소유자·시각을 고정한다
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime='2020-01-01 00:00:00 UTC' \
  -C dist -czf "dist/$NAME.tar.gz" "$NAME"
(cd dist && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
rm -rf "$STAGE"
echo "dist/$NAME.tar.gz"
cat "dist/$NAME.tar.gz.sha256"
