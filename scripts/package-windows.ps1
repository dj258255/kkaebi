# 윈도우 묶음을 만든다(#1156): release 빌드 -> dist\kkaebi-<판>-windows-x86_64.zip과 .sha256.
# 실행에 필요한 자원(셸 통합·테마·글꼴)은 kkaebi.exe 안에 들어 있어(ADR-123) 묶음에는 실행 파일, 라이선스, 설치 안내만 든다.
#   pwsh scripts/package-windows.ps1
#   $env:KK_SKIP_BUILD = "1"; pwsh scripts/package-windows.ps1   이미 만든 target\release의 exe를 쓴다
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw "cargo metadata 실패" }
$version = $meta.packages[0].version
if (-not $version) { throw "판을 읽지 못했습니다" }

if ($env:KK_SKIP_BUILD -ne "1") {
    cargo build --release --locked -p bt-app -p bt-ctl
    if ($LASTEXITCODE -ne 0) { throw "cargo build 실패" }
}
foreach ($f in "target\release\kkaebi.exe", "target\release\btctl.exe") {
    if (-not (Test-Path $f)) { throw "실행 파일이 없습니다: $f" }
}

$name = "kkaebi-$version-windows-x86_64"
$stage = Join-Path "dist" $name
$zip = Join-Path "dist" "$name.zip"
Remove-Item -Recurse -Force $stage, $zip, "$zip.sha256" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $stage "licenses") | Out-Null
Copy-Item target\release\kkaebi.exe, target\release\btctl.exe $stage
Copy-Item LICENSE $stage
Copy-Item assets\windows\INSTALL.txt (Join-Path $stage "README.txt")
Copy-Item assets\fonts\JetBrainsMono-OFL.txt, assets\fonts\SymbolsNerdFont-LICENSE.txt, assets\themes-LICENSE.txt (Join-Path $stage "licenses")

Compress-Archive -Path $stage -DestinationPath $zip -CompressionLevel Optimal
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
# sha256sum 형식(해시, 공백 둘, 파일 이름)으로 써서 리눅스에서도 `sha256sum -c`가 읽는다
[System.IO.File]::WriteAllText((Join-Path (Get-Location) "$zip.sha256"), "$hash  $name.zip`n", (New-Object System.Text.UTF8Encoding($false)))
Remove-Item -Recurse -Force $stage
Write-Output $zip
Write-Output "$hash  $name.zip"
