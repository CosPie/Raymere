#Requires -Version 7.3
# Assemble audited distribution files without copying target, profiles or caches.
# Usage from a checkout: npm ci ; npm run release ; ./scripts/package.ps1
[CmdletBinding()]
param([switch]$Versioned, [string]$SevenZip)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = (Resolve-Path -LiteralPath "$PSScriptRoot\..").Path
$version = (Get-Content -LiteralPath (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
$out = Join-Path $root 'artifacts'
if ($Versioned) { $out = Join-Path $out $version }
$null = New-Item -ItemType Directory -Force -Path $out
$release = Join-Path $root 'src-tauri\target\release'
$setup = "Raymere_$($version)_x64-setup.exe"
$portable = "Raymere_$($version)_x64-portable.zip"
$source = "Raymere_$($version)_source.zip"
$exe = Join-Path $release 'raymere.exe'
if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $version) { throw 'Release version mismatch' }
$installer = Join-Path $release "bundle\nsis\$setup"
if (!$SevenZip) {
  $cmd = Get-Command 7z.exe -ErrorAction SilentlyContinue
  $SevenZip = if ($cmd) { $cmd.Source } else { Join-Path $env:ProgramFiles '7-Zip\7z.exe' }
}
if (!(Test-Path -LiteralPath $SevenZip -PathType Leaf)) { throw 'Install full 7-Zip or pass -SevenZip with the path to 7z.exe' }
& node "$PSScriptRoot\preflight.mjs"
if ($LASTEXITCODE) { throw 'Source preflight failed' }
& node "$PSScriptRoot\notices.mjs" --check
if ($LASTEXITCODE) { throw 'Check third-party notices' }

# Only use the Git inventory, never recurse through ignored working files.
# Allow an initial review before the first commit. Later builds require a clean checkout.
$inventory = @(& git -C $root -c core.quotepath=false ls-files --cached --others --exclude-standard)
if ($LASTEXITCODE -or !$inventory) { throw 'Package from a Git checkout' }
& git -C $root rev-parse --verify --quiet HEAD | Out-Null
if ($LASTEXITCODE -eq 0) {
  $changes = & git -C $root status --porcelain --untracked-files=all
  if ($LASTEXITCODE -or $changes) { throw 'Package from a clean checkout of the release commit' }
}
$sourceFiles = @{}
foreach ($name in $inventory) {
  if ($name -notmatch '^(?:\.github/|docs/|src/|public/|scripts/|tests/|src-tauri/(?:src/|icons/|capabilities/|Cargo\.toml$|Cargo\.lock$|build\.rs$|tauri\.conf\.json$|THIRD-PARTY\.txt$)|(?:\.gitattributes|\.gitignore|\.prettierrc\.json|LICENSE|README(?:\.zh-CN)?\.md|CONTRIBUTING\.md|SECURITY\.md|package(?:-lock)?\.json|tsconfig\.json|vite\.config\.ts|playwright\.config\.ts|index\.html)$)') {
    throw "Review unexpected release file $name"
  }
  $sourceFiles[$name] = Join-Path $root $name
}
$scratch = Join-Path $root '.work'
$stage = Join-Path $scratch ('raymere-check-' + [Guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $stage
try {
  & $SevenZip x $installer "-o$stage" '-y' | Out-Null
  if ($LASTEXITCODE) { throw 'NSIS extraction failed' }
  foreach ($pair in @{'LICENSE.txt'='LICENSE'; 'THIRD-PARTY.txt'='src-tauri/THIRD-PARTY.txt'}.GetEnumerator()) {
    if ((Get-FileHash -LiteralPath (Join-Path $stage $pair.Key)).Hash -ne (Get-FileHash -LiteralPath $sourceFiles[$pair.Value]).Hash) {
      throw "Incorrect NSIS notice $($pair.Key)"
    }
  }
  $installed = Join-Path $stage 'raymere.exe'
  & node "$PSScriptRoot\preflight.mjs" --nsis $exe $installed $installer
  if ($LASTEXITCODE) { throw 'Installer verification failed' }
  foreach ($binary in @($exe,$installed)) {
    $report = Join-Path $stage 'demo.json'
    $process = Start-Process -FilePath $binary -WindowStyle Hidden -Wait -PassThru -ArgumentList '--Demo','--List','--json' -RedirectStandardOutput $report
    $result = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
    if ($process.ExitCode -ne 0 -or !$result.demo -or $result.devices.Count -ne 2) { throw 'Demo smoke test failed' }
  }
} finally {
  $resolved = (Resolve-Path -LiteralPath $stage).Path
  if ((Split-Path $resolved -Parent) -eq $scratch -and (Split-Path $resolved -Leaf) -match '^raymere-check-[0-9a-f]{32}$') {
    # Antivirus can hold an extracted executable briefly after process exit.
    for ($attempt = 0; $attempt -lt 6; $attempt++) {
      try {
        Remove-Item -LiteralPath $resolved -Recurse -Force
        break
      } catch {
        if ($attempt -eq 5) { Write-Warning 'Temporary verification files retained under .work' }
        else { Start-Sleep -Milliseconds 300 }
      }
    }
  }
}
Copy-Item -LiteralPath $exe -Destination (Join-Path $out 'Raymere.exe') -Force
Copy-Item -LiteralPath $installer -Destination (Join-Path $out $setup) -Force

function Write-RaymereZip([string]$Name, [hashtable]$Table) {
  $path = Join-Path $out $Name
  $stream = [System.IO.File]::Open($path, [System.IO.FileMode]::Create)
  try {
    $zip = [System.IO.Compression.ZipArchive]::new($stream, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
      foreach ($key in ($Table.Keys | Sort-Object)) {
        $null = [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $Table[$key], $key, [System.IO.Compression.CompressionLevel]::Optimal)
      }
    } finally { $zip.Dispose() }
  } finally { $stream.Dispose() }
  $reader = [System.IO.Compression.ZipFile]::OpenRead($path)
  try {
    if ($reader.Entries.Count -ne $Table.Count) { throw "Archive entry count mismatch for $Name" }
    foreach ($entry in $reader.Entries) {
      $file = $entry.Open()
      try { $hash = (Get-FileHash -InputStream $file -Algorithm SHA256).Hash } finally { $file.Dispose() }
      if ($hash -ne (Get-FileHash -LiteralPath $Table[$entry.FullName] -Algorithm SHA256).Hash) {
        throw "Verification failed for $($entry.FullName)"
      }
    }
    Write-Output "$Name verified $($Table.Count) files"
  } finally { $reader.Dispose() }
}
$files = @{
  'Raymere.exe'=$exe
  'THIRD-PARTY.txt'=$sourceFiles['src-tauri/THIRD-PARTY.txt']
  'LICENSE'=$sourceFiles['LICENSE']
  'README.md'=$sourceFiles['docs/PORTABLE.md']
  'SECURITY.md'=$sourceFiles['SECURITY.md']
}
foreach ($name in @('measure','bench','paired','compatibility','compare-memory')) {
  $key = "scripts/$name.ps1"
  $files[$key] = $sourceFiles[$key]
}
Write-RaymereZip $portable $files
Write-RaymereZip $source $sourceFiles
$checksums = foreach ($name in @($setup, $portable, $source)) {
  $file = Get-Item -LiteralPath (Join-Path $out $name)
  $hash = Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256
  "$($hash.Hash.ToLowerInvariant())  $name"
}
Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii -Value $checksums
$checksums
