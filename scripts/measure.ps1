# Sample one application tree, including WebView2, without changing its state.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][int]$RootId,
  [ValidateRange(1, 600)][int]$Samples = 10,
  [ValidateRange(100, 60000)][int]$IntervalMs = 1000,
  [ValidateRange(0,300)][int]$DurationSeconds = 0,
  [string]$Label = 'Sample'
)
$ErrorActionPreference = 'Stop'
$root = Get-Process -Id $RootId
$birth = $root.StartTime
$watch = [System.Diagnostics.Stopwatch]::StartNew()
$limit = if ($DurationSeconds) { 1 + [math]::Ceiling($DurationSeconds * 1000 / $IntervalMs) } else { $Samples }
$points = for ($i=0; $i -lt $limit; $i++) {
  if ($i -ne 0) {
    $delay = $IntervalMs
    if ($DurationSeconds) {
      $delay = [math]::Min([double]($i * $IntervalMs), [double]($DurationSeconds * 1000)) - ($watch.Elapsed.TotalMilliseconds - $startMs)
    }
    if ($delay -gt 0) { Start-Sleep -Milliseconds ([math]::Ceiling($delay)) }
  }
  $rows = Get-CimInstance -ClassName Win32_Process -Property ProcessId,ParentProcessId,Name,CreationDate,WorkingSetSize,PrivatePageCount,UserModeTime,KernelModeTime
  $app = $rows | Where-Object { $_.ProcessId -eq $RootId }
  if (!$app -or $root.HasExited -or [Math]::Abs(($app.CreationDate - $birth).TotalSeconds) -gt 1) {
    throw 'Application exited or PID was reused'
  }
  $tree = @($app)
  $parents = @($app.ProcessId)
  while ($parents.Count -ne 0) {
    $children = @($rows | Where-Object {
      $_.ParentProcessId -in $parents -and $_.ProcessId -notin $tree.ProcessId -and $_.CreationDate -ge $app.CreationDate
    })
    $tree += $children
    $parents = @($children | ForEach-Object { $_.ProcessId })
  }
  $cpu = 0.0
  foreach ($proc in $tree) { $cpu += ($proc.UserModeTime + $proc.KernelModeTime)/10000.0 }
  $now = $watch.Elapsed.TotalMilliseconds
  if ($i -eq 0) { $startMs = $now }
  [pscustomobject]@{
    ElapsedMs = $now
    ProcessCount = $tree.Count
    PrivateMiB = ($tree | Measure-Object -Property PrivatePageCount -Sum).Sum / 1MB
    WorkingSetMiB = ($tree | Measure-Object -Property WorkingSetSize -Sum).Sum / 1MB
    CpuMs = $cpu
    Identity = (($tree.ProcessId | Sort-Object) -join ',')
  }
}
$points = @($points)
$timespan = $points[-1].ElapsedMs - $points[0].ElapsedMs
$cpuDelta = $points[-1].CpuMs - $points[0].CpuMs
[pscustomobject]@{
  Label = $Label
  Application = $root.ProcessName
  Samples = $points.Count
  Seconds = [Math]::Round($timespan / 1000, 2)
  ProcessCount = $points[-1].ProcessCount
  PrivateMiB = [Math]::Round(($points | Measure-Object -Property PrivateMiB -Average).Average, 2)
  WorkingSetMiB = [Math]::Round(($points | Measure-Object -Property WorkingSetMiB -Average).Average, 2)
  CpuMs = if ($timespan -gt 0 -and @($points.Identity | Select-Object -Unique).Count -eq 1) { [Math]::Round($cpuDelta, 2) } else { $null }
}
