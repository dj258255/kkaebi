# Kkaebi 셸 통합(PowerShell 5.1·7+): OSC 133 명령 경계, OSC 633;E 명령 글, OSC 7 폴더.
# Kkaebi가 `pwsh -NoLogo -NoExit -Command ". ([scriptblock]::Create(...))"`로 읽힌다. 파일을 직접 점으로 읽지 않고 글을 스크립트 블록으로
# 만들어 읽는 것은 실행 정책(ExecutionPolicy)이 Restricted인 윈도우 PC에서도 되게 하려는 것이다. 사용자의 프로필($PROFILE)은 이 스크립트보다 먼저 읽힌다.
# 기능별 켜고 끄기(설정 shell-integration-features)는 환경 변수 BT_SHELL_FEATURES(켜진 이름을 쉼표로 이은 글)로 온다.
# 그 값은 이름과 맞는지 비교만 한다(Invoke-Expression 같은 것으로 읽지 않는다). 변수가 없으면 모두 꺼진 것으로 본다.
# 이 스크립트가 하는 일:
#   - `prompt` 함수를 감싼다: 앞에 133;D(명령이 돈 뒤만)·133;A;cl=line·OSC 7, 뒤에 133;B를 붙인다. 원래 prompt 글은 그대로다
#   - `PSConsoleHostReadLine`을 감싼다: 줄을 받은 뒤 633;E(명령 글)와 133;C를 보낸다(PSReadLine이 있을 때만)
# 한계: 여러 줄 프롬프트의 이어진 줄(133;P;k=s)은 표시하지 않는다. prompt를 이 스크립트 뒤에 다시 정의하는 모듈·프로필은 표지를 잃는다.
if ($global:__KkaebiIntegrated) { return }
$global:__KkaebiIntegrated = $true

$global:__KkaebiFeatures = ',' + [string]$env:BT_SHELL_FEATURES + ','
$global:__KkaebiEsc = [string][char]27
$global:__KkaebiBel = [string][char]7
# 명령이 돌았나: 줄을 받아 133;C를 보낸 뒤 첫 프롬프트에서 133;D를 보낸다(빈 줄에서 Enter만 치면 보내지 않는다)
$global:__KkaebiRan = $false
$global:__KkaebiPathDone = $false

function global:__Kkaebi-Has([string]$name) { $global:__KkaebiFeatures.Contains(",$name,") }

# 제어 문자는 공백으로(OSC를 끊고 다른 OSC를 끼우지 못하게)
function global:__Kkaebi-Clean([string]$s) { [regex]::Replace($s, '[\x00-\x1f\x7f-\x9f]', ' ') }

# 프롬프트의 폴더(길면 뒤 세 마디, 홈은 ~)
function global:__Kkaebi-TitleDir([string]$d) {
  $h = [string]$HOME
  if ($h -and ($d -eq $h -or $d.StartsWith($h + [IO.Path]::DirectorySeparatorChar))) { $d = '~' + $d.Substring($h.Length) }
  $parts = $d -split '[\\/]'
  if ($parts.Count -gt 4) { $d = [string][char]0x2026 + '/' + ($parts[($parts.Count - 3)..($parts.Count - 1)] -join '/') }
  __Kkaebi-Clean $d
}

# OSC 7 글. 파일 시스템 폴더가 아니거나(레지스트리 등) UNC 경로면 보내지 않는다. 드라이브 경로는 `/C:/폴더`로 적는다
function global:__Kkaebi-Osc7 {
  $loc = Get-Location
  if ($loc.Provider.Name -ne 'FileSystem') { return '' }
  $p = ([string]$loc.ProviderPath) -replace '\\', '/'
  if ($p.StartsWith('//')) { return '' }
  if ($p -match '^[A-Za-z]:') { $p = '/' + $p }
  # 폴더 이름은 믿을 수 없는 글이다: 제어 문자를 지워 이름 안의 ESC·BEL이 OSC를 끊지 못하게 한다
  $p = $p -replace '[\x00-\x1f\x7f-\x9f]', ''
  $h = ([System.Net.Dns]::GetHostName()) -replace '[\x00-\x1f\x7f-\x9f/]', ''
  "$($global:__KkaebiEsc)]7;kitty-shell-cwd://$h$p$($global:__KkaebiBel)"
}

# 줄을 받은 뒤 보낼 글: 633;E(명령 글, \와 ;는 VS Code 규칙) + 133;C. 비어 있는 줄이면 빈 글
function global:__Kkaebi-CommandMarks([string]$line) {
  if ([string]::IsNullOrWhiteSpace($line)) { return '' }
  $global:__KkaebiRan = $true
  $e = $global:__KkaebiEsc; $b = $global:__KkaebiBel
  $clean = __Kkaebi-Clean $line
  $out = ''
  if (__Kkaebi-Has 'cursor') { $out += "$e[0 q" }
  if (__Kkaebi-Has 'title') {
    $t = if ($clean.Length -gt 200) { $clean.Substring(0, 200) } else { $clean }
    $out += "$e]2;$t$b"
  }
  $cmd = $clean.Replace('\', '\\').Replace(';', '\x3b')
  $out += "$e]633;E;$cmd$b$e]133;C$b"
  $out
}

$global:__KkaebiOriginalPrompt = $function:prompt

function global:prompt {
  # 맨 앞에서 읽는다: 이 함수가 불리기 직전 명령의 성공 여부와 네이티브 종료 코드
  $ok = $?
  $code = $global:LASTEXITCODE
  $e = $global:__KkaebiEsc; $b = $global:__KkaebiBel
  $out = ''
  if ($global:__KkaebiRan) {
    $global:__KkaebiRan = $false
    $exit = 0
    if (-not $ok) { if (($code -is [int]) -and $code -ne 0) { $exit = $code } else { $exit = 1 } }
    $out += "$e]133;D;$exit$b"
  }
  $out += "$e]133;A;cl=line$b"
  $out += __Kkaebi-Osc7
  # path: 사용자의 프로필이 PATH를 다시 쓴 뒤인 첫 프롬프트에서 한 번, 없을 때만 끝에 더한다
  if ((__Kkaebi-Has 'path') -and -not $global:__KkaebiPathDone) {
    $global:__KkaebiPathDone = $true
    $bin = [string]$env:BT_BIN_DIR
    $sep = [string][IO.Path]::PathSeparator
    if ($bin -and [IO.Path]::IsPathRooted($bin) -and ($bin -notmatch '[\x00-\x1f\x7f]') -and ($bin.IndexOf($sep) -lt 0)) {
      if (([string]$env:PATH -split [regex]::Escape($sep)) -notcontains $bin) { $env:PATH = [string]$env:PATH + $sep + $bin }
    }
  }
  # cursor: 프롬프트에서는 깜박이는 막대
  if (__Kkaebi-Has 'cursor') { $out += "$e[5 q" }
  # title: 프롬프트에서는 폴더
  if (__Kkaebi-Has 'title') { $out += "$e]2;$(__Kkaebi-TitleDir ([string](Get-Location)))$b" }
  __Kkaebi-WrapReadLine
  $p = ''
  try {
    if ($global:__KkaebiOriginalPrompt) { $p = [string](& $global:__KkaebiOriginalPrompt) } else { $p = 'PS> ' }
  } catch { $p = 'PS> ' }
  # 원래 prompt가 종료 코드를 바꿔도 사용자가 보는 값은 그대로 둔다
  $global:LASTEXITCODE = $code
  $out + $p + "$e]133;B$b"
}

# 줄을 받은 직후 명령 글과 133;C를 보낸다. PSReadLine이 없으면(드문 호스트) 감싸지 않아 133;D도 나오지 않는다.
# PSReadLine을 우리가 불러오지 않는다: `-Command`로 읽히는 시점에는 호스트가 아직 PSReadLine을 올리지 않았을 수 있고,
# 그때 직접 불러오면 호스트의 초기화와 어긋날 수 있다(ConPTY에서 빈 프롬프트가 되풀이되는 것이 보였다, #1151).
# 그래서 형식이 이미 있으면 바로, 없으면 첫 프롬프트(호스트가 PSReadLine을 올린 뒤)에서 감싼다
$global:__KkaebiReadLineWrapped = $false
function global:__Kkaebi-WrapReadLine {
  if ($global:__KkaebiReadLineWrapped) { return }
  if (-not ('Microsoft.PowerShell.PSConsoleReadLine' -as [type])) { return }
  $global:__KkaebiReadLineWrapped = $true
  function global:PSConsoleHostReadLine {
    # PSReadLine 자신의 정의와 같은 호출: $?를 세 번째 인자로 넘긴다. PSReadLine 2.x에는 인자 두 개짜리 ReadLine이 없어
    # 예외가 나고 호스트가 빈 줄로 받아 프롬프트만 되풀이된다(#1151). PSReadLine 1.x(Windows PowerShell 5.1)에서는 확인하지 못했다
    $lastRunStatus = $?
    Microsoft.PowerShell.Core\Set-StrictMode -Off
    $line = [Microsoft.PowerShell.PSConsoleReadLine]::ReadLine($Host.Runspace, $ExecutionContext, $lastRunStatus)
    $marks = __Kkaebi-CommandMarks $line
    # 호스트의 글쓰기(WriteConsole)로 보내 한글 같은 비 ASCII 명령 글이 콘솔 코드 페이지에 깨지지 않게 한다
    if ($marks) { $Host.UI.Write($marks) }
    $line
  }
}
__Kkaebi-WrapReadLine
