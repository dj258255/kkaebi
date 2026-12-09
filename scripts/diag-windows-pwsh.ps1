# 윈도우 CI 진단(#1151): ConPTY 없이 `pwsh -NoProfile`로 셸 통합 스크립트를 읽어 오류·PSReadLine 상태·감싼 함수를 찍는다.
# 앱을 띄우는 시험(smoke-windows.ps1)이 PowerShell에서 깨질 때 원인이 스크립트인지 pwsh·ConPTY인지 가르는 단서다. 실패해도 CI를 막지 않는다(정보).
$ErrorActionPreference = 'Continue'
$script = Join-Path $PSScriptRoot '..\assets\shell-integration\powershell\kkaebi.ps1'
Write-Host "pwsh $($PSVersionTable.PSVersion) / $($PSVersionTable.PSEdition) / host=$($Host.Name)"
Write-Host "PSReadLine 불러짐(스크립트 전): $([bool](Get-Module PSReadLine))"
Write-Host "PSHOME=$PSHOME"
foreach ($n in 'AllUsersAllHosts', 'AllUsersCurrentHost', 'CurrentUserAllHosts', 'CurrentUserCurrentHost') {
  $f = $PROFILE.$n
  $has = Test-Path $f
  Write-Host "프로필 $n = $f 있음=$has"
  if ($has) { Get-Content $f -TotalCount 80 | ForEach-Object { Write-Host "    | $_" } }
}
$Error.Clear()
. ([scriptblock]::Create([IO.File]::ReadAllText($script)))
Write-Host "읽은 뒤 오류 $($Error.Count)개"
$Error | ForEach-Object { Write-Host "  오류: $($_.ToString())" }
Write-Host "PSReadLine 불러짐(스크립트 뒤): $([bool](Get-Module PSReadLine)) 판=$((Get-Module PSReadLine).Version)"
Write-Host "PSConsoleReadLine 형식: $([bool]('Microsoft.PowerShell.PSConsoleReadLine' -as [type]))"
$c = Get-Command PSConsoleHostReadLine -ErrorAction SilentlyContinue
Write-Host "PSConsoleHostReadLine 정의됨: $([bool]$c)"
if ($c) { Write-Host $c.Definition }
Write-Host "prompt 한 번(이스케이프를 보이게): " ((prompt) -replace [char]27, '<ESC>' -replace [char]7, '<BEL>')
exit 0
