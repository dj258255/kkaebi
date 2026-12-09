# 윈도우에서 깨비가 실제로 창을 띄우고 ConPTY 셸을 돌리는지 잰다(#1151). CI의 "윈도우 실행 시험" 작업이 부른다.
#   pwsh -File scripts/smoke-windows.ps1                 target\debug의 kkaebi.exe·btctl.exe를 쓴다(없으면 실패)
#   $env:KK_BIN_DIR = 'target\release'; ...              다른 폴더를 쓴다
#   $env:KK_OUT_DIR = '폴더'                              로그·창 그림을 남길 폴더(기본: .\smoke-windows-out)
#   $env:KK_REQUIRE_PWSH = '1'                           PowerShell(pwsh)이 없으면 2부를 건너뛰지 않고 실패한다(CI)
# 설정(APPDATA)·상태와 제어 통로 폴더(LOCALAPPDATA)·홈(USERPROFILE)·임시 폴더는 모두 임시 폴더로 바꾼다(사용자 설정을 건드리지 않는다).
# 1부: 기본 셸(%ComSpec% = cmd.exe)에 btctl로 보내고 읽는다. 2부: --shell-integration=powershell로 띄워 OSC 133·7이 ConPTY를 지나 앱에 닿는지 본다.
# 단계마다 이름을 찍고, 실패하면 무엇이 왜 실패했는지와 앱 로그 끝을 보인다. 실패해도 로그와 화면 그림을 OutDir에 남긴다.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$BinDir = if ($env:KK_BIN_DIR) { $env:KK_BIN_DIR } else { 'target\debug' }
$OutDir = if ($env:KK_OUT_DIR) { $env:KK_OUT_DIR } else { Join-Path (Get-Location) 'smoke-windows-out' }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
if (-not (Test-Path $BinDir)) { Write-Error "실패: 실행 파일 폴더가 없다: $BinDir"; exit 1 }
$BinDir = (Resolve-Path $BinDir).Path
$KK = Join-Path $BinDir 'kkaebi.exe'
$CTL = Join-Path $BinDir 'btctl.exe'

$script:Step = 0
$script:App = $null
$script:Log = Join-Path $OutDir 'kkaebi.log'
$Root = Join-Path ([System.IO.Path]::GetTempPath()) ('kk-smoke-' + [System.Guid]::NewGuid().ToString('N').Substring(0, 8))

function Step([string]$name) { $script:Step++; Write-Host "[$($script:Step)] $name" }

function Save-Screen([string]$name) {
  # 화면 그림은 가능한 만큼만 남긴다. 대화형 데스크톱이 없으면 비어 있거나 실패할 수 있다(그 사실도 정보다)
  try {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $path = Join-Path $OutDir $name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host "    화면 그림: $path ($($b.Width)x$($b.Height))"
  } catch {
    Write-Host "    화면 그림을 남기지 못했다(무시): $($_.Exception.Message)"
  }
}

function Dump-Log {
  [Console]::Error.WriteLine("----- 앱 로그 끝(전체는 $($script:Log)) -----")
  foreach ($f in @($script:Log, "$($script:Log).out")) {
    if (Test-Path $f) { Get-Content $f -Tail 60 | ForEach-Object { [Console]::Error.WriteLine($_) } }
  }
  [Console]::Error.WriteLine('-----')
}

function Fail([string]$why) {
  [Console]::Error.WriteLine("실패 [$($script:Step)]: $why")
  Save-Screen 'screen-on-failure.png'
  try {
    # 화면을 넘친 줄까지(스크롤백 전체) 남긴다. 앱이 살아 있을 때만 된다
    $all = & $CTL get-text --extent all 2>&1 | Out-String
    Set-Content -Path (Join-Path $OutDir 'scrollback-on-failure.txt') -Value $all -Encoding UTF8
    $head = $all.Substring(0, [Math]::Min(1500, $all.Length))
    [Console]::Error.WriteLine("----- 화면+스크롤백 앞 1500자 -----`n$head`n-----")
  } catch {}
  Dump-Log
  throw "smoke-failed"
}

# btctl을 부르고 출력(표준 출력+오류)을 글로 돌려준다. 종료 코드는 $script:CtlCode
function Ctl([string[]]$ctlArgs) {
  $o = & $CTL @ctlArgs 2>&1 | Out-String
  $script:CtlCode = $LASTEXITCODE
  $o.TrimEnd()
}

function Wait-Until([scriptblock]$cond, [int]$seconds) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) {
    if (& $cond) { return $true }
    Start-Sleep -Milliseconds 200
  }
  return $false
}

function Start-App([string[]]$appArgs) {
  # 이 프로세스의 환경을 물려받는다(아래에서 이미 격리했다). 로그는 표준 오류(env_logger)
  $p = @{
    FilePath = $KK; PassThru = $true
    RedirectStandardOutput = "$($script:Log).out"; RedirectStandardError = $script:Log
  }
  if ($appArgs -and $appArgs.Count -gt 0) { $p.ArgumentList = $appArgs }
  $script:App = Start-Process @p
}

# 앱이 뜰 때까지 ping(최대 30초). 앱이 죽으면 바로 실패한다
function Wait-Ping {
  $o = ''
  $up = $false
  $end = (Get-Date).AddSeconds(30)
  while ((Get-Date) -lt $end) {
    if ($script:App.HasExited) { Fail "앱이 죽었다(종료 코드 $($script:App.ExitCode)). 창을 띄우지 못했을 수 있다" }
    $o = Ctl @('ping')
    if ($script:CtlCode -eq 0) { $up = $true; break }
    Start-Sleep -Milliseconds 300
  }
  if (-not $up) { Fail "btctl ping이 30초 안에 닿지 않았다: $o" }
  Write-Host "    ping: $o"
}

function Stop-App-Politely([string]$shellExitText) {
  Ctl @('send', '--enter', $shellExitText) | Out-Null
  if ($script:CtlCode -ne 0) { Fail 'btctl send(exit) 실패' }
  if (-not $script:App.WaitForExit(15000)) { Fail "exit 뒤 15초가 지나도 앱이 끝나지 않았다" }
  $script:App = $null
}

try {
  # --- 준비: 사용자 환경이 결과를 바꾸지 않게 환경을 격리한다 ---
  Step '필요한 것 확인과 환경 격리'
  foreach ($f in @($KK, $CTL)) {
    if (-not (Test-Path $f)) { Fail "실행 파일이 없다: $f (먼저 cargo build -p bt-app -p bt-ctl)" }
  }
  foreach ($d in 'appdata', 'localappdata', 'home', 'tmp', 'cwd test') { New-Item -ItemType Directory -Force -Path (Join-Path $Root $d) | Out-Null }
  $env:APPDATA = Join-Path $Root 'appdata'
  $env:LOCALAPPDATA = Join-Path $Root 'localappdata'
  $env:USERPROFILE = Join-Path $Root 'home'
  $env:HOME = $env:USERPROFILE
  $env:TEMP = Join-Path $Root 'tmp'
  $env:TMP = $env:TEMP
  $env:RUST_LOG = if ($env:RUST_LOG) { $env:RUST_LOG } else { 'info' }
  $env:RUST_BACKTRACE = '1'
  foreach ($v in 'BT_SOCKET', 'BT_TAB_ID', 'SHELL') { Remove-Item "Env:$v" -ErrorAction SilentlyContinue }
  # 기본 셸은 %ComSpec%(cmd.exe)다. 사용자의 환경이 바꾼 값을 쓰지 않게 못 박는다
  $env:ComSpec = Join-Path $env:SystemRoot 'System32\cmd.exe'
  Write-Host "    격리 폴더: $Root"

  # ======== 1부: cmd.exe ========
  Step 'kkaebi 띄우기(기본 셸 %ComSpec% = cmd.exe)'
  Start-App @()

  Step '제어 통로가 열릴 때까지 ping(최대 30초)'
  Wait-Ping

  Step '깨비 창과 통로 파일: 앱 프로세스의 주 창(GUI 서브시스템이라 콘솔 창이 아니다), 파이프 이름 파일(<pid>.sock)'
  # 콘솔 서브시스템이면 앱 자신의 콘솔 창이 주 창으로 잡힌다(제목이 cmd.exe·경로). 그 창이면 실패로 센다(#1151)
  $hasWindow = Wait-Until { $script:App.Refresh(); $script:App.MainWindowHandle -ne 0 } 15
  Write-Host "    주 창 핸들=$($script:App.MainWindowHandle) 제목=$($script:App.MainWindowTitle)"
  if (-not $hasWindow) { Fail '15초가 지나도 깨비의 주 창이 없다(핸들 0). 대화형 데스크톱이 없는 세션이거나 창을 못 띄웠다' }
  # 창 제목은 셸이 정하므로(cmd.exe 경로 등) 제목으로 가르지 않는다. 대신 실행 파일이 GUI 서브시스템(PE 헤더 값 2)인지 본다
  $pe = [System.IO.File]::ReadAllBytes($KK)
  $peOff = [BitConverter]::ToInt32($pe, 0x3C)
  $subsystem = [BitConverter]::ToUInt16($pe, $peOff + 24 + 68)
  Write-Host "    kkaebi.exe 서브시스템=$subsystem (2=GUI, 3=콘솔)"
  if ($subsystem -ne 2 -and -not $env:KK_ALLOW_CONSOLE) { Fail "kkaebi.exe가 GUI 서브시스템이 아니다(콘솔 창이 따로 뜬다): $subsystem" }
  $run = Join-Path $env:LOCALAPPDATA 'Kkaebi\run'
  $record = Join-Path $run "$($script:App.Id).sock"
  if (-not (Test-Path $record)) { Fail "파이프 이름 파일이 없다: $record ($(Get-ChildItem $run -ErrorAction SilentlyContinue | ForEach-Object Name))" }

  Step '탭 목록(list)에 탭이 하나 이상'
  $list = Ctl @('list')
  if ($script:CtlCode -ne 0 -or [string]::IsNullOrWhiteSpace($list)) { Fail "탭이 하나도 없거나 btctl list가 실패했다: $list" }
  Write-Host $list

  # 친 줄(echo)에는 %KKV%가 그대로 있고, 출력에만 계산된 42가 나오게 해서 에코와 출력을 가른다
  Step 'ASCII 명령 보내기: 계산 결과(42)가 화면에 나오는지'
  Ctl @('send', '--enter', 'set /a KKV=20+22') | Out-Null
  if ($script:CtlCode -ne 0) { Fail 'btctl send 실패' }
  Ctl @('send', '--enter', 'echo KK-ASCII-%KKV%-END') | Out-Null
  $o = Ctl @('wait', '--timeout', '15', '--', 'KK-ASCII-42-END')
  if ($script:CtlCode -ne 0) { Fail "15초 안에 셸 출력(KK-ASCII-42-END)이 나오지 않았다. 셸이 안 떴거나 ConPTY가 막힘: $o" }

  Step '한글·한자·이모지 보내기(PTY 바이트 왕복)'
  $wide = '한글 漢字 ' + [char]::ConvertFromUtf32(0x1F600) + ' ABC'
  Ctl @('send', '--enter', "echo KK-$wide-END") | Out-Null
  if ($script:CtlCode -ne 0) { Fail 'btctl send(한글) 실패' }
  $o = Ctl @('wait', '--timeout', '15', '--', "KK-$wide-END")
  if ($script:CtlCode -ne 0) { Fail "15초 안에 `"KK-$wide-END`"가 나오지 않았다: $o" }

  Step 'get-text로 화면 글 읽기'
  $screen = Ctl @('get-text')
  if ($script:CtlCode -ne 0) { Fail "btctl get-text 실패: $screen" }
  Set-Content -Path (Join-Path $OutDir 'screen.txt') -Value $screen -Encoding UTF8
  if (-not $screen.Contains('KK-ASCII-42-END')) { Fail "get-text에 ASCII 출력이 없다. 읽은 글: $($screen.Substring(0, [Math]::Min(400, $screen.Length)))" }
  if (-not $screen.Contains("KK-$wide-END")) { Fail "get-text에 한글·넓은 글자 출력이 없다(칸 폭·글 읽기 문제). 읽은 글: $($screen.Substring(0, [Math]::Min(400, $screen.Length)))" }

  Step '읽기 전용 ping 한 번 더(앱이 살아 있는지)'
  if ($script:App.HasExited) { Fail '앱이 도중에 죽었다' }

  Step '+show-face 출력을 파일로 받기(GUI 서브시스템은 리디렉션한 출력만 나온다), 한글·한자 글꼴(정보)'
  $faceFile = Join-Path $OutDir 'show-face.txt'
  Start-Process -FilePath $KK -ArgumentList @('+show-face', '--string', '한漢') -Wait -NoNewWindow -RedirectStandardOutput $faceFile -RedirectStandardError "$faceFile.err"
  $face = if (Test-Path $faceFile) { Get-Content $faceFile -Raw -Encoding UTF8 } else { '' }
  if ([string]::IsNullOrWhiteSpace($face)) { Fail "+show-face 출력이 리디렉션한 파일에 없다. 오류: $(Get-Content "$faceFile.err" -Raw -ErrorAction SilentlyContinue)" }
  Write-Host $face.TrimEnd()
  if ($face -notmatch 'U\+D55C .* found in face' -or $face -notmatch 'U\+6F22 .* found in face') {
    Write-Host '    (경고) 한글 또는 한자를 그릴 글꼴을 찾지 못했다(#1149). 화면에 네모로 그려질 수 있다'
  }

  Step '창 그림 남기기'
  Save-Screen 'screen.png'

  Step '렌더 길 로그(정보: GPU·WARP·CPU 중 어디로 그리는지)'
  Start-Sleep -Milliseconds 500
  if (Test-Path $script:Log) {
    $lines = Get-Content $script:Log | Where-Object { $_ -match 'GPU|CPU|surface|어댑터|adapter|WARP|dx12|Dx12' } | Select-Object -First 10
    if ($lines) { $lines | ForEach-Object { Write-Host "    $_" } } else { Write-Host '    (렌더 길을 알리는 로그 줄이 없다)' }
  }

  Step '셸에 exit를 보내 앱이 끝나는지(마지막 창을 닫으면 끝남)'
  Stop-App-Politely 'exit'

  Step '끝난 앱이 파이프 이름 파일을 치웠는지'
  if (Test-Path $record) { Fail "앱이 끝났는데 이름 파일이 남았다: $record" }

  # ======== 2부: PowerShell 셸 통합 ========
  $pwsh = Get-Command pwsh -ErrorAction SilentlyContinue
  if (-not $pwsh) {
    if ($env:KK_REQUIRE_PWSH) { Fail 'pwsh가 없다(KK_REQUIRE_PWSH가 켜져 있다)' }
    Write-Host '건너뜀: pwsh가 없어 2부(PowerShell 셸 통합)를 하지 않는다'
  } else {
    # 대조군(정보): 셸 통합 없이 pwsh만 띄워 같은 글을 보낸다. 이것도 안 되면 원인은 우리 스크립트가 아니라 ConPTY 위의 pwsh다(#1151)
    Step "대조군: 셸 통합 없이 pwsh만(-e $($pwsh.Source) -NoLogo), 정보"
    # 프롬프트 되풀이가 화면을 덮기 전에 창 크기·입력 리디렉션 여부·준비 표시를 읽어 남긴다
    # cmd.exe(앱에서 잘 돈다)가 pwsh를 띄우는 배치 파일로 감싸 pwsh가 곧바로 끝나도 종료 코드와 화면이 남게 한다.
    # 종료 코드는 pwsh-exit.txt, 화면 글은 pause 덕에 탭에 남는다
    $batch = Join-Path $OutDir 'ctl.cmd'
    $exitFile = Join-Path $OutDir 'pwsh-exit.txt'
    Remove-Item $exitFile -ErrorAction SilentlyContinue
    $cmdText = @(
      '@echo off',
      "`"$($pwsh.Source)`" -NoLogo -NoProfile -NoExit -Command `"[Console]::WindowWidth; [Console]::WindowHeight; [Console]::IsInputRedirected; [Console]::IsOutputRedirected; 'KK-READY'`"",
      "echo exit=%errorlevel%> `"$exitFile`"",
      'echo KK-PWSH-ENDED',
      'pause'
    )
    Set-Content -Path $batch -Value $cmdText -Encoding ASCII
    Start-App @('-e', (Join-Path $env:SystemRoot 'System32\cmd.exe'), '/c', $batch)
    Wait-Ping
    $null = Ctl @('wait', '--timeout', '15', '--', 'KK-READY')
    if (Test-Path $exitFile) { Write-Host "    pwsh 종료 코드 기록: $(Get-Content $exitFile -Raw)" } else { Write-Host '    (pwsh가 아직 끝나지 않았거나 종료 코드 파일이 없다)' }
    $early = Ctl @('get-text', '--extent', 'all')
    Set-Content -Path (Join-Path $OutDir 'screen-pwsh-control-early.txt') -Value $early -Encoding UTF8
    Write-Host '    --- 대조군 pwsh가 처음에 찍은 것(창 너비·높이, 입력·출력 리디렉션) ---'
    Write-Host $early.Substring(0, [Math]::Min(600, $early.Length))
    Write-Host '    ---'
    Ctl @('send', '--enter', '$x = 20 + 22; Write-Output (''KK-PS-'' + $x + ''-END'')') | Out-Null
    $o = Ctl @('wait', '--timeout', '30', '--', 'KK-PS-42-END')
    $ctlScreen = Ctl @('get-text', '--extent', 'all')
    Set-Content -Path (Join-Path $OutDir 'screen-pwsh-control.txt') -Value $ctlScreen -Encoding UTF8
    Save-Screen 'screen-pwsh-control.png'
    if ($script:CtlCode -ne 0 -or -not $ctlScreen.Contains('KK-PS-42-END')) {
      Write-Host '    (경고) 대조군도 PowerShell 출력이 나오지 않았다: 셸 통합 스크립트가 아니라 ConPTY 위의 pwsh 자체 문제다'
    } else {
      Write-Host '    대조군 통과: 셸 통합 없이는 pwsh가 돈다'
    }
    if ($script:App.WaitForExit(3000)) { $script:App = $null } else { Stop-Process -Id $script:App.Id -Force -ErrorAction SilentlyContinue; $script:App.WaitForExit(5000) | Out-Null; $script:App = $null }
    Start-Sleep -Milliseconds 500

    # 변형(정보): 같은 셸 통합 명령줄에 -NoProfile만 더해 -e로 띄운다. 이것만 되면 원인은 러너의 모든 사용자 프로필($PSHOME\\Profile.ps1 등)이다(#1151)
    Step '변형: 셸 통합 명령줄 + -NoProfile(정보)'
    $env:BT_SHELL_INTEGRATION_DIR = (Resolve-Path (Join-Path $PSScriptRoot '..\assets\shell-integration')).Path
    $env:BT_SHELL_FEATURES = 'cursor,title,path'
    $integ = '. ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:BT_SHELL_INTEGRATION_DIR ''powershell/kkaebi.ps1''))))'
    Start-App @('-e', $pwsh.Source, '-NoLogo', '-NoProfile', '-NoExit', '-Command', $integ)
    Wait-Ping
    Ctl @('send', '--enter', '$x = 20 + 22; Write-Output (''KK-PS-'' + $x + ''-END'')') | Out-Null
    $null = Ctl @('wait', '--timeout', '20', '--', 'KK-PS-42-END')
    $okNoProfile = ($script:CtlCode -eq 0)
    $varScreen = Ctl @('get-text', '--extent', 'all')
    Set-Content -Path (Join-Path $OutDir 'screen-integration-noprofile.txt') -Value $varScreen -Encoding UTF8
    if ($okNoProfile) { Write-Host '    변형 통과: -NoProfile을 주면 셸 통합 스크립트가 돈다(원인은 러너의 프로필)' } else { Write-Host '    (경고) 변형도 실패: 프로필이 원인이 아니다' }
    if ($script:App.WaitForExit(3000)) { $script:App = $null } else { Stop-Process -Id $script:App.Id -Force -ErrorAction SilentlyContinue; $script:App.WaitForExit(5000) | Out-Null; $script:App = $null }
    Remove-Item Env:BT_SHELL_INTEGRATION_DIR, Env:BT_SHELL_FEATURES -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500

    Step "kkaebi 띄우기(--shell-integration=powershell, pwsh=$($pwsh.Source))"
    Start-App @('--shell-integration=powershell')
    Step '제어 통로 ping'
    Wait-Ping

    Step 'PowerShell 명령 보내기: 42가 화면에 나오는지(친 줄에는 + $x +가 그대로)'
    # 큰따옴표는 네이티브 인자 전달에서 깨지기 쉬워 쓰지 않는다
    Ctl @('send', '--enter', '$x = 20 + 22; Write-Output (''KK-PS-'' + $x + ''-END'')') | Out-Null
    if ($script:CtlCode -ne 0) { Fail 'btctl send(PowerShell) 실패' }
    $o = Ctl @('wait', '--timeout', '30', '--', 'KK-PS-42-END')
    if ($script:CtlCode -ne 0) { Fail "30초 안에 PowerShell 출력(KK-PS-42-END)이 나오지 않았다. pwsh가 안 떴거나 -Command 스크립트가 셸을 깼다: $o" }

    function Tab-Info {
      $j = Ctl @('list', '--json')
      if ($script:CtlCode -ne 0) { return $null }
      $t = $j | ConvertFrom-Json
      if ($t -is [array]) { $t[0] } else { $t }
    }
    function Has-Prop($o, [string]$n) { $null -ne $o -and $o.PSObject.Properties.Name -contains $n }

    Step 'OSC 133;D가 ConPTY를 지나 앱에 닿았는지(list의 last_exit_code = 0)'
    $ok = Wait-Until { $t = Tab-Info; (Has-Prop $t 'last_exit_code') -and $t.last_exit_code -eq 0 } 15
    if (-not $ok) {
      Fail ("종료 코드가 앱에 닿지 않았다(ConPTY가 OSC 133을 삼켰거나 셸 통합이 안 실렸다). list: " + (Ctl @('list', '--json')))
    }

    Step 'OSC 133;C·D 사이 글: get-text --extent last-output이 방금 명령의 출력'
    $last = Ctl @('get-text', '--extent', 'last-output')
    if ($script:CtlCode -ne 0 -or -not $last.Contains('KK-PS-42-END')) { Fail "last-output에 명령 출력이 없다: $last" }

    Step '실패한 네이티브 명령의 종료 코드(7)'
    Ctl @('send', '--enter', 'cmd /c exit 7') | Out-Null
    $ok = Wait-Until { $t = Tab-Info; (Has-Prop $t 'last_exit_code') -and $t.last_exit_code -eq 7 } 15
    if (-not $ok) { Fail ("종료 코드 7이 앱에 닿지 않았다. list: " + (Ctl @('list', '--json'))) }

    Step 'OSC 7: Set-Location 뒤 앱이 아는 작업 폴더가 바뀌는지(공백이 든 폴더)'
    $target = Join-Path $Root 'cwd test'
    Ctl @('send', '--enter', "Set-Location -LiteralPath '$target'") | Out-Null
    $ok = Wait-Until { $t = Tab-Info; (Has-Prop $t 'cwd') -and $t.cwd -and ($t.cwd -replace '/', '\').TrimEnd('\') -like '*\cwd test' } 15
    if (-not $ok) { Fail ("OSC 7 폴더가 앱에 닿지 않았다. list: " + (Ctl @('list', '--json'))) }

    Step 'PowerShell 화면 글 남기기'
    $screen = Ctl @('get-text')
    Set-Content -Path (Join-Path $OutDir 'screen-powershell.txt') -Value $screen -Encoding UTF8
    Save-Screen 'screen-powershell.png'

    Step 'PowerShell에 exit를 보내 앱이 끝나는지'
    Stop-App-Politely 'exit'
  }

  Write-Host "윈도우 실행 시험 통과 ($($script:Step)단계). 산출물: $OutDir"
  $code = 0
} catch {
  if ($_.Exception.Message -ne 'smoke-failed') {
    [Console]::Error.WriteLine("실패 [$($script:Step)]: 예상하지 못한 오류: $($_.Exception.Message)")
    [Console]::Error.WriteLine($_.ScriptStackTrace)
    Save-Screen 'screen-on-failure.png'
    Dump-Log
  }
  $code = 1
} finally {
  # 내가 띄운 앱만 끈다
  if ($script:App -and -not $script:App.HasExited) { Stop-Process -Id $script:App.Id -Force -ErrorAction SilentlyContinue }
  Remove-Item -Recurse -Force $Root -ErrorAction SilentlyContinue
}
exit $code
