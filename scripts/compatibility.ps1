# Read-only. Export model and capability flags only, never our full --Diagnose reply.
[CmdletBinding()]
param([string]$Executable = "$PSScriptRoot\..\src-tauri\target\release\raymere.exe")
$ErrorActionPreference = 'Stop'
$app = (Resolve-Path -LiteralPath $Executable).Path
$data = & $app --Diagnose --json | Out-String | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $data.demo -or !$data.devices) { throw 'No physical display report' }
$displays = foreach ($row in $data.devices) {
  $display = $row.display
  $readable = foreach ($feature in $row.features.PSObject.Properties) {
    if ($null -ne $feature.Value.result.Ok) { $feature.Name }
  }
  [ordered]@{
    model = $display.name
    connector = $display.connector
    width = $display.width
    height = $display.height
    hz = $display.refresh
    route = $display.kind
    matching = $display.identity
    brightnessReadable = $null -ne $row.raw
    otherReadableVcp = @($readable)
    hdrSupported = $display.hdrSupported
    hdrActive = $display.hdr
    hdrSource = $display.hdrSource
    hdrSwitchable = $display.hdrSwitchable
    hdrLimited = $display.hdrLimited
  }
}
[ordered]@{
  version = (Get-Item -LiteralPath $app).VersionInfo.ProductVersion
  windowsBuild = [Environment]::OSVersion.Version.Build
  readOnly = $true
  displays = @($displays)
} | ConvertTo-Json -Depth 6
