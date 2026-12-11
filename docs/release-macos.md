# macOS 배포: 서명과 공증

다른 Mac에서 Kkaebi.app을 열 수 있으려면 Apple Developer ID로 서명하고 Apple에 공증을 받아야 합니다. 그렇지 않으면 Gatekeeper가 막습니다. 계정과 인증서는 범수 님 몫이고, 나머지는 `scripts/bundle-macos.sh`가 합니다(#88).

## 한 번만 준비

1. Apple Developer Program에 가입합니다(유료).
2. Xcode나 developer.apple.com에서 **Developer ID Application** 인증서를 만들어 키체인에 넣습니다. 이름 확인:
   ```bash
   security find-identity -v -p codesigning
   # "Developer ID Application: 이름 (TEAMID)"
   ```
3. 공증용 키체인 프로필을 만듭니다. 비밀번호는 appleid.apple.com에서 만든 앱 전용 암호입니다. 저장소에는 아무것도 남지 않습니다.
   ```bash
   xcrun notarytool store-credentials kkaebi-notary \
     --apple-id "애플 ID 메일" --team-id TEAMID --password "앱 전용 암호"
   ```

## 배포판 만들기

```bash
scripts/bundle-macos.sh --sign "Developer ID Application: 이름 (TEAMID)" --notarize kkaebi-notary --dmg
```

순서: release 빌드 → 앱 묶음 → `btctl`과 앱을 하드닝 런타임·타임스탬프로 서명(`scripts/kkaebi.entitlements`) → zip으로 공증 제출과 기다림 → 스테이플 → `spctl` 검사 → DMG 만들기·서명·공증·스테이플. 결과는 `dist/Kkaebi.app`과 `dist/Kkaebi-판.dmg`입니다.

환경 변수 `BT_SIGN_IDENTITY`, `BT_NOTARY_PROFILE`로도 줄 수 있습니다.

## 계정 없이

옵션 없이 돌리면 하드닝 런타임으로 임시 서명합니다. 이 컴퓨터에서만 뜹니다. 하드닝 런타임에서 앱과 셸이 도는지는 이 방식으로 확인했습니다(아래).

## 권한(entitlements)

지금은 비어 있습니다. Kkaebi가 띄우는 셸과 그 안의 프로그램은 각자의 서명으로 돌기 때문에 앱에 따로 권한이 필요 없습니다. 더할 것이 생기면 이유와 함께 이 절에 적습니다.

## 확인한 것과 하지 않은 것

- 확인함(2026-11-06, macOS 26.3.1): 하드닝 런타임 임시 서명(`flags=0x10002(adhoc,runtime)`), `codesign --verify --strict` 통과, `open`으로 앱이 뜨고 로그인 셸(zsh)이 돌며 `btctl run`이 됨, DMG `hdiutil verify` 통과.
- 이 확인은 CPU 길이 기본이던 때(위 날짜)의 것입니다.
- 확인함(2026-12-11, 0.136.0 빌드, 한 번): Developer ID로 서명한 앱(하드닝 런타임 `flags=0x10000(runtime)`, 타임스탬프)을 HOME·TMPDIR를 따로 둔 채 띄워 GPU 길(`GPU 창 길: Apple M2 Pro`, Metal)이 열리고, 제어 소켓으로 보낸 `/bin/sh`의 `printf`가 돌았습니다. 같은 앱을 공증에 내 `Accepted`(공증 기록의 경고 0건), 스테이플, `spctl --assess` 결과 `source=Notarized Developer ID`.
- 0.137.0부터 릴리스 DMG는 `--sign`·`--notarize`로 만듭니다. 처음 깔기 시험(`.github/workflows/brew-install.yml`)이 깨끗한 러너에 cask로 깐 앱을 `spctl --assess`로 봅니다.
- 하지 않음: 사람이 다른 Mac에서 받아 눌러 열어 보기. 설정 창 도우미(`kkaebi-settings`)를 서명판에서 띄워 보기.

## 공식 Homebrew cask로 가기

공식 목록(homebrew/cask)에 들어가면 tap과 신뢰 등록 없이 `brew install --cask kkaebi` 한 줄로 깔립니다. Ghostty가 그렇습니다. 지금은 우리 tap(`dj258255/tap`)에만 있습니다.

2026-12-11에 `brew audit --new --online --cask dj258255/tap/kkaebi`를 돌렸을 때 걸린 것은 둘입니다(`brew style`은 통과):

| 걸린 것 | Homebrew 기준 | 누가 |
|---|---|---|
| `Signature verification failed for Kkaebi.app` | 공식 cask는 Gatekeeper 검사를 통과해야 합니다([Acceptable Casks](https://docs.brew.sh/Acceptable-Casks)). Developer ID 서명과 공증이 필요합니다 | 범수 님: Apple Developer Program 가입과 인증서(위 "한 번만 준비") |
| `GitHub repository not notable enough` | 앱을 만든 사람이 직접 올릴 때는 별 225·포크 90·지켜봄 90 중 하나([Package Acceptance Policy](https://docs.brew.sh/Package-Acceptance-Policy)). 그 밖의 사람이 올리면 75·30·30 중 하나. 기준을 넘어도 받는 것은 메인테이너가 정합니다 | 쓰는 사람이 늘어야 합니다. 그 자리에 저장소 수치는 모두 0이었습니다 |

순서:

1. 서명·공증 배포판을 만듭니다(위 "배포판 만들기"). 0.137.0에서 했습니다.
2. 릴리스 DMG를 서명판으로 바꾸고, tap cask의 `caveats`("그래도 열기" 안내)를 지웁니다. 0.137.0에서 했습니다.
3. 인지도 기준을 넘으면 tap의 `Casks/kkaebi.rb`를 그대로 homebrew/cask에 PR로 냅니다. 내기 전에 `brew audit --new --online --cask`와 `brew style --cask`를 통과시키고, 그 저장소의 CONTRIBUTING(커밋 하나, 메시지 `kkaebi 판`, 도구로 쓴 글이면 그렇다고 밝히기)을 따릅니다.
4. 공식 cask가 받아들여지면 tap의 cask는 지우거나 옮김 표시를 두고, README 설치 절을 한 줄로 바꿉니다.

tap cask는 공식 형식으로 맞춰 두었습니다(`zap` 절, 설명에 플랫폼 이름을 넣지 않음). Intel Mac은 지금처럼 받지 않습니다(`depends_on arch: :arm64`).
