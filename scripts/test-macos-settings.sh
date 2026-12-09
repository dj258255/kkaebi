#!/bin/bash
# 설정 창(macos/settings/)의 시험(#1081).
#   scripts/test-macos-settings.sh                    빌드가 되는지 + fixture.json 해석 시험
#   scripts/test-macos-settings.sh --snapshot 파일.png [그룹 id] [light|dark] [검색어]  창을 띄우지 않고 fixture로 그린 PNG
# 실제 깨비를 부르지 않는다. 임시 파일은 mktemp 폴더에 둔다
set -euo pipefail
cd "$(dirname "$0")/.."
M=macos/settings
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
if [ "${1:-}" = "--snapshot" ]; then
  swiftc -parse-as-library -target arm64-apple-macos14 $M/Schema.swift $M/SaveQueue.swift $M/Runner.swift $M/Store.swift $M/Views.swift $M/Preview.swift $M/ThemePair.swift $M/ThemeGallery.swift $M/Tests/Snapshot.swift -o "$T/snap"
  KKAEBI_SETTINGS_FIXTURE="$PWD/$M/fixture.json" "$T/snap" "${2:?출력 PNG 경로가 필요합니다}" "${3:-}" "${4:-}" "${5:-}"
  exit 0
fi
swiftc -O -target arm64-apple-macos14 $M/*.swift -o "$T/kkaebi-settings"
echo "kkaebi-settings 빌드 성공"
swiftc -target arm64-apple-macos14 $M/Schema.swift $M/ThemePair.swift $M/SaveQueue.swift $M/Runner.swift $M/Tests/main.swift -o "$T/parse-test"
"$T/parse-test" "$M/fixture.json"
