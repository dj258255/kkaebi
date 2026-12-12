# 깨비 (Kkaebi)

<img src="docs/images/icon.png" width="96" alt="깨비 아이콘: 어두운 터미널 화면 왼쪽 위에 푸른 도깨비불 불꽃, 눈은 터미널 글자 > 와 -">

> Rust로 만든 터미널. Ghostty 설정을 그대로 읽고, 한글 입력이 깨지지 않고, kitty의 쓸 만한 기능까지 들어 있습니다. macOS가 중심이고 리눅스·윈도우 묶음도 있습니다.
>
> 이름은 도깨비의 준말입니다. Ghostty(유령)를 본보기로 삼은 한국 터미널이라는 뜻입니다. 0.126.0까지는 b-terminal이라는 이름이었고, 그때의 설정(`~/.config/b-terminal/config`)도 그대로 읽습니다.

<img src="docs/images/window-demo.png" width="760" alt="Kkaebi 창. 위쪽 탭 줄에 탭 셋이 있고 가운데 cargo build 탭 아래에 일하는 중을 알리는 파란 막대가 있다. 왼쪽 칸에는 한글 문장, 16색·256색·24비트 색, 굵게·기울임·밑줄·물결 밑줄·겹밑줄·반전·취소선 글자, 둥근 상자 선과 막대, 색 이모지와 링크가 있고, 오른쪽으로 나눈 칸에는 cargo test 출력이 있다">

- 아직 1.0 전입니다. 처음이면 [docs/overview.md](docs/overview.md)부터.
- 순수 터미널입니다. AI 에이전트 목록·상태 같은 작업 화면은 넣지 않고 [b-studio](https://github.com/dj258255/b-studio)가 맡습니다([ADR-005](docs/decisions.md#adr-005-b-terminal은-순수-터미널이고-ai-작업-화면은-b-studio가-맡는다)).

## 장점

**Ghostty 설정·키를 그대로**
- 설정 문법, 키 묶음 문법(`ctrl+a>n`, `global:`, `chain=`), 기본 키(⌘T·⌘D·⌘F·⌘⇧P)가 Ghostty와 같습니다.
- `import-ghostty = true` 한 줄로 Ghostty 설정을 읽습니다.
- Ghostty를 깔지 않아도 됩니다. 테마 1243개, JetBrains Mono, Nerd Font 기호가 앱에 들어 있습니다.

**한글**
- macOS 한글 입력기에서 조합 중 스페이스·Enter가 사라지던 문제를 고친 winit을 씁니다.
- 조합 중에 창이나 칸을 옮기면 조합하던 글자를 원래 칸에 확정합니다.
- 한글·CJK·이모지는 VT 엔진이 센 폭(두 칸) 그대로 그려 옆 글자를 덮지 않습니다.

**AI 코딩 CLI가 잘 돕니다**
- Shift+Enter 줄바꿈(kitty 키보드), 깜빡임 없는 다시 그리기(모드 2026), 괄호 붙여넣기.
- 데스크톱 알림(OSC 9·99·777), 진행 표시(OSC 9;4).
- 프로그램 상태(OSC 7501): Claude Code·Codex가 "일하는 중·기다림·끝남"을 보내면 탭에 표시하고, 보고 있지 않은 탭이면 알립니다.

**스크립트로 조종**
- `btctl`: 탭 열기, 글 넣기, 화면 읽기, 명령 돌리고 종료 코드 받기(`btctl run`), 이벤트 받기(`btctl watch`).
- Ghostty 1.4와 같은 AppleScript 사전. Ghostty용 스크립트를 앱 이름만 바꿔 씁니다.

**kitty·iTerm2에서 가져온 것**
- kitty 그래픽(유니코드 자리표시 포함)과 키보드 프로토콜, 세션 파일, 화면 가장자리 패널, 마커, 커서 흔적, 세로 탭 줄, 유니코드 글자 넣기.
- vi 복사 모드: 키보드만으로 스크롤백을 돌며 고르고 복사(`ctrl+shift+x`).
- 탭 묶음: 이름·색이 붙은 묶음으로 탭을 모으고 접기.
- 트리거: 출력 줄이 정규식에 맞으면 칠하기·알림·벨. 글 보내기·명령 실행은 일부러 없습니다.

**안전한 기본값**
- 붙여넣는 글 안의 ESC·Ctrl-C 같은 위험 제어 바이트는 공백으로 바꿉니다. 붙여넣기 구간을 빠져나와 명령을 실행시키는 길을 막습니다.
- 프로그램이 클립보드를 읽으려 하면(OSC 52) 먼저 묻습니다.
- 터미널 출력이 할 수 있는 일을 넓히는 설정(ENQ 답, 창 크기 바꾸기 등)은 기본으로 꺼 둡니다.
- 제어 소켓은 같은 사용자만 닿는 폴더(0700)에 둡니다.

**빠름**
- macOS는 GPU(wgpu)로 그립니다. 한 줄이 바뀔 때 프레임 시간 중앙값 0.44~0.55ms(M2 Pro 한 기기에서 잼, [실험 E9](docs/experiments/2026-11-11-e9-frame-pacing.md)).

## 다른 터미널과 비교

Ghostty 1.4.0 기준. Ghostty·kitty 칸은 각 프로젝트의 문서와 소스로 확인했습니다(실행해 견주지는 않음).

| | Kkaebi | Ghostty | kitty |
|---|---|---|---|
| Ghostty 설정 문법 | ○ | ○ | ✗ |
| kitty 그래픽·키보드 | ○ | ○ | ○ |
| kitty 세션 파일·패널·마커 | ○ | ✗ | ○ |
| vi 복사 모드 | ○ | ✗ | ✗ |
| 탭 묶음 | ○ | ✗ | ✗ |
| 출력 트리거 | ○ | ✗ | ✗ |
| AppleScript | ○ | ○ | ✗ |
| 명령줄 원격 조종 | `btctl` | ✗ | `kitten @` |
| VT 엔진 | alacritty_terminal(고친 사본) | 자체 | 자체 |
| 새 판 알림·업데이트 | 알림, Homebrew로 미리 받기 | ○ | ✗ |
| Sixel | ✗ | ✗ | ✗ |

## 설치

| 운영체제 | 가장 쉬운 길 | 다른 길 |
|---|---|---|
| macOS (Apple Silicon, 14 이상) | `brew install --cask kkaebi` (아래 tap 두 줄 먼저) | DMG를 받아 Applications로 끌어다 놓기 |
| 리눅스 (x86_64) | 데비안·우분투 `.deb`, 페도라 `.rpm` | AppImage, tar.gz |
| 윈도우 (x86_64) | `scoop install kkaebi/kkaebi` (버킷 추가 먼저) | zip을 풀고 `kkaebi.exe` |

받는 곳은 모두 [GitHub 릴리스](https://github.com/dj258255/kkaebi/releases)이고, 파일마다 `.sha256`이 곁에 있습니다.

### macOS — Homebrew

```sh
brew tap dj258255/tap
brew trust --tap dj258255/tap   # Homebrew 7부터 바깥 tap은 신뢰 등록이 필요합니다
brew install --cask kkaebi      # brew install kkaebi 도 같습니다
```

- `/Applications/Kkaebi.app`에 들어가고 `kkaebi`·`btctl` 명령도 연결됩니다. Launchpad·Spotlight·Alfred에서 찾을 수 있습니다. Ghostty·kitty·WezTerm처럼 cask 하나만 둡니다.
- 다른 터미널과 다른 점은 처음 두 줄(tap 추가·신뢰 등록)뿐입니다. 공식 Homebrew 목록은 저장소 인지도 기준을 넘어야 들어갈 수 있어 아직 우리 tap에 있습니다([docs/release-macos.md](docs/release-macos.md)).
- 올리기: `brew upgrade --cask kkaebi`(설정 `auto-update = download`면 새 판을 미리 받아 둡니다).
- 0.136.0까지 있던 소스 빌드 formula(`kkaebi`)는 없앴습니다. 깔아 두었다면 `brew uninstall --formula kkaebi` 뒤 위 명령으로 깝니다.

### macOS — Homebrew 없이

[릴리스](https://github.com/dj258255/kkaebi/releases)에서 `Kkaebi-<판>.dmg`를 받아 열고, Kkaebi를 응용 프로그램 폴더로 끌어다 놓습니다.

- 0.137.0부터 앱과 DMG는 Developer ID로 서명하고 Apple 공증을 받았습니다. 더블클릭하면 바로 열립니다(0.136.0까지는 처음 열 때 시스템 설정에서 "그래도 열기"를 눌러야 했습니다).
- 터미널에서 `kkaebi`·`btctl` 명령을 쓰려면 `/Applications/Kkaebi.app/Contents/MacOS`를 PATH에 넣습니다.
- 소스에서 직접(Rust 1.87 이상, Xcode 명령줄 도구):

```bash
scripts/bundle-macos.sh --install   # ~/Applications/Kkaebi.app (btctl도 앱 안에, 이 Mac용 임시 서명)
open ~/Applications/Kkaebi.app
```

- 개발 중에는 `cargo run --release -p bt-app`.
- Finder에서 폴더를 오른쪽 눌러 "서비스" → "New Kkaebi Tab Here"로 그 폴더에서 새 탭을 엽니다.

### 리눅스 (x86_64)

| 배포판 | 파일 | 설치 |
|---|---|---|
| 데비안·우분투 계열 | `kkaebi_<판>_amd64.deb` | `sudo apt install ./kkaebi_<판>_amd64.deb` |
| 페도라·RHEL 계열 | `kkaebi-<판>-1.x86_64.rpm` | `sudo dnf install ./kkaebi-<판>-1.x86_64.rpm` |
| 배포판 상관없이 | `kkaebi-<판>-x86_64.AppImage` | `chmod +x` 뒤 실행(FUSE가 없으면 `--appimage-extract-and-run`) |
| 설치하지 않고 | `kkaebi-<판>-linux-x86_64.tar.gz` | 풀고 `bin/kkaebi` 실행(내 계정에만 넣는 법은 묶음의 `README.txt`) |

```sh
sha256sum -c kkaebi_<판>_amd64.deb.sha256   # 받은 파일 확인
```

- deb·rpm은 `kkaebi`·`btctl`을 `/usr/bin`에, 메뉴 항목과 아이콘을 `/usr/share`에 둡니다. deb·rpm·AppImage는 0.137.0부터 있고, ubuntu-24.04에서 빌드해 그 무렵(glibc 2.39) 이후 배포판이 필요합니다. 오래된 배포판은 tar.gz를 씁니다.
- 패키지 저장소(apt·dnf 저장소, AUR, Flathub)는 아직 없어 새 판은 새 파일을 받아 다시 깝니다.

### 윈도우 (x86_64)

[Scoop](https://scoop.sh)으로:

```powershell
scoop bucket add kkaebi https://github.com/dj258255/scoop-bucket
scoop install kkaebi/kkaebi
```

- `kkaebi`·`btctl` 명령과 시작 메뉴 바로가기가 생깁니다. 올리기: `scoop update kkaebi`. 버킷은 Homebrew tap처럼 우리 저장소([dj258255/scoop-bucket](https://github.com/dj258255/scoop-bucket))입니다.
- winget(`winget install dj258255.Kkaebi`)은 [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)에 냈고 그쪽 심사를 기다립니다. 받아들여지기 전에는 위 Scoop이나 zip을 씁니다.
- Scoop 없이: `kkaebi-<판>-windows-x86_64.zip`을 받아 풀고 `kkaebi.exe`를 실행합니다(`Get-FileHash .\kkaebi-<판>-windows-x86_64.zip -Algorithm SHA256`으로 `.sha256` 파일과 견줍니다).
- 윈도우 실행 파일은 코드 서명이 없어 SmartScreen이 처음에 막을 수 있습니다("추가 정보" → "실행").

### 리눅스·윈도우가 macOS와 다른 점

- 설정 창이 없습니다. "설정 열기"는 설정 파일을 엽니다(리눅스 `xdg-open`, 윈도우 메모장). 파일은 리눅스 `~/.config/kkaebi/config`, 윈도우 `%APPDATA%\kkaebi\config`.
- 윈도우의 기본 셸은 `%ComSpec%`(`cmd.exe`)입니다. `shell-integration = powershell`이면 PATH의 `pwsh`(없으면 `powershell`)를 셸 통합(명령 블록·종료 코드·작업 폴더 이어받기)과 함께 띄웁니다. `command`로 셸을 직접 정하면 셸 통합은 싣지 않습니다.
- 링크와 파일은 리눅스 `xdg-open`, 윈도우 `explorer.exe`로 엽니다.
- 한글·한자처럼 기본 대체 글꼴에 없는 글자는 시스템에 깔린 글꼴에서 찾아 그립니다.
- 셸 통합·테마·글꼴은 실행 파일 안에 있어 어디에 두어도 돕니다.
- CI에서 리눅스는 가상 화면(Xvfb)에 띄워 셸과 주고받는 것까지, 윈도우는 창을 띄워 `cmd.exe`·PowerShell과 주고받는 것까지, 그리고 각 패키지를 깔아 실행하는 것까지 확인합니다. 실제 데스크톱에서 써 본 것은 아닙니다.
- 소스에서 빌드: `cargo build --release -p bt-app -p bt-ctl`, 묶음은 `scripts/package-linux.sh`, `pwsh scripts/package-windows.ps1`(`dist/`에 나옵니다).

## 기본 키

| 키 | 하는 일 |
|---|---|
| ⌘C / ⌘V | 복사 / 붙여넣기 |
| ⌘⇧V | 고른 글 붙여넣기(고르기만 하면 앱 안 선택 클립보드에 담김) |
| ⌘N / ⌘T / ⌘W | 새 창 / 새 탭 / 칸 닫기 |
| ⌘1~9, ⌘⇧[ / ⌘⇧] | 탭 옮기기 |
| ⌘D / ⌘⇧D | 오른쪽 / 아래로 나누기 |
| ⌘[ / ⌘], ⌘⌥방향키 | 칸 옮기기 |
| ⌘⌃방향키 / ⌘⌃= / ⌘⇧Enter | 경계 밀기 / 칸 크기 고르게 / 칸 크게 보기 |
| ⌘↑ / ⌘↓ | 앞·뒤 프롬프트로(셸 통합) |
| ⌘F | 스크롤백에서 찾기 |
| ⌘⇧P | 명령 팔레트 |
| ⌘K | 화면 지우기 |
| ⌘= / ⌘- / ⌘0 | 글자 크기(칸마다) |
| ⌘⇧, | 설정 다시 읽기 |
| ⌘클릭 | 링크 열기 |
| ⌥ 누른 채 끌기 | 사각 고르기 |

- 모든 키는 `keybind`로 바꿉니다([docs/configuration.md](docs/configuration.md#키-묶음)).
- 퀵 터미널: `keybind = global:ctrl+backquote=toggle_quick_terminal`이면 어느 앱에서든 Ctrl-`로 띄우고 숨깁니다.

## 설정

macOS에서는 Cmd+,로 설정 창이 열려 눈으로 보며 바꿀 수 있습니다. 설정 파일은 메뉴 "설정 파일 열기…"로 엽니다.

`~/.config/kkaebi/config`에 Ghostty와 같은 문법으로 씁니다.

```
theme = Dracula
font-family = D2Coding
font-size = 15
cursor-style = bar
window-padding-x = 12
background-opacity = 0.9   # 창 뒤가 살짝 비침(설정 창 "모양" 맨 위에도 있음)
```

<img src="docs/images/config-dracula-d2coding.png" width="760" alt="위 설정으로 띄운 Kkaebi. Dracula 색, D2Coding 글꼴로 한글이 두 칸에 꼭 맞게 놓이고, 맨 아래 줄에 막대 커서가 있다">

- 키 목록과 기본값: [docs/configuration.md](docs/configuration.md)
- 테마 목록: `kkaebi --list-themes`
- 지금 적용된 값: `kkaebi --show-config`

### 프롬프트 꾸미기

- 프롬프트는 셸이 그립니다. Kkaebi에는 프롬프트 테마를 넣지 않았습니다(Ghostty·kitty도 같음).
- Nerd Font 기호가 앱에 들어 있어 아이콘용 글꼴을 따로 깔지 않아도 됩니다.
- zsh + [Powerlevel10k](https://github.com/romkatv/powerlevel10k):

```sh
brew install powerlevel10k
echo 'source "$(brew --prefix)/share/powerlevel10k/powerlevel10k.zsh-theme"' >> ~/.zshrc
exec zsh   # 처음 띄우면 모양을 묻습니다. 다시 고르려면 p10k configure
```

<img src="docs/images/prompt-p10k.png" width="760" alt="Kkaebi에서 띄운 Powerlevel10k 프롬프트. 왼쪽에 사과·폴더·git 아이콘과 ~/my-project, main 브랜치, 오른쪽 끝에 시각과 시계 아이콘이 있고 한글과 16색 팔레트가 보인다">

- 테마는 바탕색과 기본 16색만 바꿉니다. 아래는 기본·Catppuccin Mocha·TokyoNight·Dracula.
- Powerlevel10k 기본 설정은 256색 번호를 직접 써서 테마를 바꿔도 프롬프트 색은 그대로입니다. 따라가게 하려면 `p10k configure`에서 "8 colors".

<img src="docs/images/prompt-themes.png" width="760" alt="같은 Powerlevel10k 화면을 네 테마로 띄워 2×2로 모은 그림. 바탕과 팔레트는 테마마다 다르고 프롬프트 색은 같다">

- [Starship](https://starship.rs)(bash·zsh·fish 공용): `brew install starship` 뒤 `~/.zshrc`에 `eval "$(starship init zsh)"`.

### 함께 쓰는 도구

- 도구마다 따로 맞춘 것은 없습니다. 표준 기능(Nerd Font 아이콘, 트루컬러, kitty 그래픽·키보드, 마우스, 괄호 붙여넣기)으로 돕니다.
- 격리한 시험 앱(0.126.0, macOS 26.3.1)에서 한 번씩 띄워 본 결과:

| 도구 | 판 | 본 것 |
|---|---|---|
| [starship](https://starship.rs) | 1.27.0 | 브랜치 아이콘, 📦·🦀 이모지, 오래 걸린 명령의 `took 2s` |
| [fzf](https://github.com/junegunn/fzf) | 0.75.0 | `--height 12 --border` 테두리 창, `77`로 거르고 Enter → `77` 출력 |
| [lazygit](https://github.com/jesseduffield/lazygit) | 0.66.3 | 상태·파일·diff 창, `q`로 끄면 셸 프롬프트로 돌아옴 |
| [btop](https://github.com/aristocratos/btop) | 1.4.8 | CPU 점자 그래프와 색, `q`로 끄면 셸 프롬프트로 돌아옴 |
| [yazi](https://github.com/sxyazi/yazi) | 26.9.1 | 파일 아이콘, 그림 미리보기(kitty 그래픽의 유니코드 자리표시) |

<img src="docs/images/tools-yazi-fzf.png" width="760" alt="왼쪽은 yazi. 파일 목록에서 icon.png를 고르자 오른쪽 칸에 Kkaebi 앱 아이콘 그림이 그려졌다. 오른쪽은 starship 프롬프트에서 seq 1 100을 fzf로 넘겨 77로 거른 화면">

## 원격 조종(btctl)

탭 안의 셸에는 `BT_SOCKET`(제어 소켓)과 `BT_TAB_ID`(탭 번호)가 들어 있습니다.

```bash
# 앱 안의 btctl: ~/Applications/Kkaebi.app/Contents/MacOS/btctl (또는 cargo install --path crates/bt-ctl)
btctl list                               # 탭 목록
btctl new --cwd ~/dev -- htop            # 새 탭에서 htop
btctl new --split right -- tail -f log   # 이 칸을 나눠 오른쪽에서 tail
btctl send --tab 2 --enter "make test"   # 2번 탭에 글과 Enter
btctl read --tab 2 --lines 2000          # 스크롤백까지 2000줄 읽기
btctl wait --tab 2 --timeout 30 -- 준비됨  # 그 글이 나올 때까지 기다림
btctl run --tab 2 -- cargo test          # 돌리고 끝날 때까지 기다려 출력·종료 코드(셸 통합)
btctl watch                              # 상태 바뀜·명령 끝·알림을 한 줄 JSON으로 계속 받기
```

- 전체 명령: `btctl --help`
- 소켓은 같은 사용자만 닿습니다(폴더 0700, 소켓 0600). 경계는 [SECURITY.md](SECURITY.md).

## AppleScript

Ghostty 1.4와 같은 사전입니다. 창·탭·터미널 객체를 읽고, 창·탭·분할을 만들고, 글·키·마우스를 보내고, 키 묶음 동작을 부릅니다.

```applescript
tell application "Kkaebi"
    set t to focused terminal of selected tab of front window
    input text "make test" to t
    send key "enter" to t
    set r to split t direction right
    perform action "goto_tab:1" on r
    new tab in front window with configuration {initial working directory:"/tmp", command:"htop"}
end tell
```

- 처음에 macOS가 자동화 허락을 묻습니다. 끄려면 `macos-applescript = false`.
- `input text`는 붙여넣기로 들어갑니다(vim에서는 명령이 아니라 글자로 들어감).

## AI 코딩 CLI와 쓰기

- Claude Code·Codex·Gemini CLI는 설정 없이 돕니다.
- 탭 상태(OSC 7501)는 Claude Code 2.1.295 이상과 Codex가 설정 없이 보냅니다(tmux 안에서는 안 보냄).
- 두 CLI 모두 자기 알림은 아는 터미널(iTerm2·kitty·Ghostty 등)에서만 보냅니다. Kkaebi에서 받으려면 직접 켭니다.

```bash
# Claude Code: ~/.claude/settings.json 에 { "preferredNotifChannel": "ghostty" }
export FORCE_HYPERLINK=1   # 파일·주소를 OSC 8 링크로(⌘클릭으로 엶)
```

```toml
# Codex: ~/.codex/config.toml
[tui]
notification_method = "osc9"
```

- 위 알림은 탭 상태 알림과 겹칠 수 있습니다.
- 앱 묶음으로 돌면 알림을 눌러 그 탭으로 갑니다.

### 터미널 이름을 보는 프로그램

- Kkaebi는 다른 터미널인 척하지 않습니다(`TERM_PROGRAM=kkaebi`, XTVERSION `kkaebi <판>`).
- 몇몇 프로그램은 이름이 `kitty`·`ghostty`일 때만 그림을 씁니다. 그럴 때 쓰는 우회(소스에서 읽음, 2026-11-26):

| 프로그램 | 우회 |
|---|---|
| Claude Code(그림) | `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1` |
| snacks.nvim | `SNACKS_GHOSTTY=1` |
| tmux | `set -as terminal-features ',kkaebi*:kittygraphics'`(실행해 보지 않음) |
| Yazi | 필요 없음(kitty 질의로 정함, 0.126.0에서 그림 미리보기 확인) |

## 문서

- [docs/overview.md](docs/overview.md): 한눈에(무엇인가, Ghostty와 같은 점·다른 점, 구조, 보안, 한계)
- [docs/configuration.md](docs/configuration.md): 설정 키와 기본값, 키 묶음
- [docs/troubleshooting.md](docs/troubleshooting.md): 겪은 증상과 해결
- [SECURITY.md](SECURITY.md): 보안 경계와 취약점 제보
- [먼저 볼 ADR](docs/decisions.md#먼저-볼-adr): 설계 결정 중 먼저 읽을 것
- [ROADMAP.md](ROADMAP.md), [CHANGELOG.md](CHANGELOG.md): 판마다의 계획과 변경
- [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md): 기여 방법, 코딩 에이전트용 규칙

## 라이선스

MIT
