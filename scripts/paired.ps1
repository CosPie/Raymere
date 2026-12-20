# Alternate releases on identical simulated input. No monitor writes.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Baseline,
  [string]$Candidate = "$PSScriptRoot\..\src-tauri\target\release\raymere.exe",
  [ValidateRange(1,50)][int]$Pairs = 5
)
$ErrorActionPreference = 'Stop'
$bins = @{baseline=$Baseline; candidate=$Candidate}
$trials = for ($i = 1; $i -le $Pairs; $i++) {
  $order = if ($i % 2) { 'baseline','candidate' } else { 'candidate','baseline' }
  foreach ($side in $order) {
    $result = & "$PSScriptRoot\bench.ps1" -Executable $bins[$side] -Runs 1 | ConvertFrom-Json
    [ordered]@{pair=$i; side=$side; version=$result.Version; sha256=$result.SHA256; core=$result.Runs[0].Core; ui=$result.Runs[0].UI}
  }
}
[ordered]@{trials=@($trials)} | ConvertTo-Json -Depth 10
