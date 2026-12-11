#!/bin/bash
# winget·Scoop 매니페스트를 릴리스 파일로 채운다(#1182). packaging/ 아래 틀의 __VERSION__·__URL__·__SHA256_*__를 바꿔 dist/packaging/에 쓴다.
# 어디에도 올리지 않는다(microsoft/winget-pkgs, Scoop 버킷에는 채운 파일을 사람이 PR로 낸다).
#   scripts/packaging-manifests.sh 0.136.0 [zip과 .sha256이 있는 폴더(기본 dist)]
#   KK_BASE_URL=http://127.0.0.1:8765 scripts/packaging-manifests.sh 0.136.0    내려받는 주소 앞부분을 바꾼다(로컬 시험용)
#   KK_OUT=폴더                                                                    쓸 곳(기본 dist/packaging)
set -euo pipefail
cd "$(dirname "$0")/.."

[ $# -ge 1 ] || { echo "쓰는 법: $0 <판> [폴더]" >&2; exit 2; }
VERSION=$1
DIST=${2:-dist}
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "판 모양이 아닙니다: $VERSION" >&2; exit 2; }

ZIP="kkaebi-$VERSION-windows-x86_64.zip"
[ -f "$DIST/$ZIP.sha256" ] || { echo "$DIST/$ZIP.sha256이 없습니다" >&2; exit 1; }
SHA=$(cut -d' ' -f1 "$DIST/$ZIP.sha256" | tr -d '\r\n' | tr 'A-F' 'a-f')
[[ "$SHA" =~ ^[0-9a-f]{64}$ ]] || { echo "sha256 모양이 아닙니다: $SHA" >&2; exit 1; }
# zip이 곁에 있으면 해시가 맞는지도 본다
if [ -f "$DIST/$ZIP" ]; then
  got=$(sha256sum "$DIST/$ZIP" | cut -d' ' -f1)
  [ "$got" = "$SHA" ] || { echo "$ZIP의 sha256이 .sha256 파일과 다릅니다" >&2; exit 1; }
fi

BASE=${KK_BASE_URL:-https://github.com/dj258255/kkaebi/releases/download/v$VERSION}
OUT=${KK_OUT:-dist/packaging}
SHA_UPPER=$(printf '%s' "$SHA" | tr 'a-f' 'A-F')
rm -rf "$OUT"
mkdir -p "$OUT/winget" "$OUT/scoop"

fill() { # 틀 쓸-파일
  sed -e "s|__VERSION__|$VERSION|g" \
      -e "s|__URL__|$BASE/$ZIP|g" \
      -e "s|__SHA256_UPPER__|$SHA_UPPER|g" \
      -e "s|__SHA256_LOWER__|$SHA|g" "$1" > "$2"
  if grep -q '__[A-Z0-9_]*__' "$2"; then echo "채우지 못한 자리가 있습니다: $2" >&2; exit 1; fi
}
for f in packaging/winget/*.yaml; do fill "$f" "$OUT/winget/$(basename "$f")"; done
fill packaging/scoop/kkaebi.json "$OUT/scoop/kkaebi.json"
echo "$OUT"
find "$OUT" -type f | sort
