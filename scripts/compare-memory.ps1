# Guided crossover protocol. Does not open, modify or terminate applications.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$OutputFile,
  [ValidateRange(1,20)][int]$Pairs = 5,
  [ValidateRange(5,60)][int]$Warmup = 10,
  [ValidateRange(1,60)][int]$Seconds = 60
)
$ErrorActionPreference = 'Stop'
if (Test-Path -LiteralPath $OutputFile) { throw 'Choose a new results file' }
$records = @()
for ($i = 1; $i -le $Pairs; $i++) {
  $order = if ($i % 2) { 'Raymere','Twinkle Tray' } else { 'Twinkle Tray','Raymere' }
  foreach ($product in $order) {
    Write-Host "Round $i. Start $product alone in tray mode, with the agreed settings."
    $rootId = [int](Read-Host 'Enter the root process ID')
    $root = Get-Process -Id $rootId
    $version = $root.MainModule.FileVersionInfo.ProductVersion
    $flags = Read-Host 'Settings and display conditions (omit private data)'
    foreach ($stage in 'cold-tray','quick-panel','settings','return-to-tray') {
      $null = Read-Host "Press Enter, then put $product in $stage within $Warmup s. Wait for the next prompt"
      Start-Sleep -Seconds $Warmup
      if ($root.HasExited) { throw 'Root process exited' }
      $result = & "$PSScriptRoot\measure.ps1" -RootId $rootId -Label $stage -DurationSeconds $Seconds
      $note = Read-Host 'Did this state persist? Enter if yes, otherwise record reason and actual seconds'
      $records += [ordered]@{pair=$i; product=$product; version=$version; settings=$flags; warmup=$Warmup; measurement=$result; valid=(!$note); exclusion=$note}
      ConvertTo-Json -InputObject $records -Depth 6 | Set-Content -LiteralPath $OutputFile -Encoding utf8
    }
    Write-Host "Exit $product before continuing."
  }
}
