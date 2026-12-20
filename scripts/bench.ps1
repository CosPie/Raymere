# Run the built-in benchmarks on simulated monitors. Never sends DDC/WMI writes.
[CmdletBinding()]
param(
  [string]$Executable = "$PSScriptRoot\..\src-tauri\target\release\raymere.exe",
  [ValidateRange(1,100)][int]$Runs = 5
)
$ErrorActionPreference = 'Stop'
$app = (Resolve-Path -LiteralPath $Executable).Path
function Get-LumaMeasurement([string]$Switch) {
  $raw = & $app $Switch | Out-String
  if ($LASTEXITCODE -ne 0) { throw "Benchmark failed for $Switch ($LASTEXITCODE)" }
  $data = ConvertFrom-Json -InputObject $raw
  if (!$data.simulated -or $data.monitors.Count -ne 2 -or $data.finalRaw -ne 83 -or $data.events -ne 240) {
    throw 'Unexpected simulator output'
  }
  foreach ($m in $data.monitors) {
    if ($m.failures -or $m.submitted -ne ($m.merged + $m.writes) -or $m.writes -lt 1) {
      throw 'A simulated device failed to drain its queue correctly'
    }
  }
  $data
}
$results = for ($i = 1; $i -le $Runs; $i++) {
  [pscustomobject]@{
    Iteration = $i
    Core = Get-LumaMeasurement '--benchmark'
    UI = Get-LumaMeasurement '--benchmark-ui'
  }
}
[pscustomobject]@{
  Version = (Get-Item -LiteralPath $app).VersionInfo.ProductVersion
  SHA256 = (Get-FileHash -LiteralPath $app -Algorithm SHA256).Hash
  Runs = @($results)
} | ConvertTo-Json -Depth 9
