param(
    [Parameter(Mandatory = $true)]
    [string]$Executable,
    [string]$Config = "examples/valid/single_dependency.toml",
    [ValidateRange(1, 1000)]
    [int]$Runs = 15,
    [ValidateRange(0, 100)]
    [int]$Warmups = 2
)

$ErrorActionPreference = "Stop"
$exePath = (Resolve-Path $Executable).Path
$configPath = (Resolve-Path $Config).Path
$times = [System.Collections.Generic.List[double]]::new()
$peakMib = [System.Collections.Generic.List[double]]::new()
$baselineOutput = $null

for ($i = 0; $i -lt ($Warmups + $Runs); $i++) {
    $info = [System.Diagnostics.ProcessStartInfo]::new($exePath)
    $info.ArgumentList.Add("--format")
    $info.ArgumentList.Add("json")
    $info.ArgumentList.Add("analyze")
    $info.ArgumentList.Add("--config")
    $info.ArgumentList.Add($configPath)
    $info.ArgumentList.Add("--dependence-tier")
    $info.ArgumentList.Add("unrestricted")
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.UseShellExecute = $false
    $process = [System.Diagnostics.Process]::new()
    $process.StartInfo = $info
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    if (-not $process.Start()) { throw "Could not start TailCheck" }
    $outTask = $process.StandardOutput.ReadToEndAsync()
    $errTask = $process.StandardError.ReadToEndAsync()
    $sampledPeak = 0L
    while (-not $process.WaitForExit(10)) {
        try { $process.Refresh(); $sampledPeak = [Math]::Max($sampledPeak, $process.WorkingSet64) } catch { }
    }
    try { $process.Refresh(); $sampledPeak = [Math]::Max($sampledPeak, $process.WorkingSet64) } catch { }
    $clock.Stop()
    $output = $outTask.GetAwaiter().GetResult()
    $errorText = $errTask.GetAwaiter().GetResult()
    if ($process.ExitCode -notin @(0, 1, 2)) { throw "TailCheck exited $($process.ExitCode): $errorText" }
    $result = $output | ConvertFrom-Json
    if ($null -eq $baselineOutput) { $baselineOutput = $output }
    elseif ($output -cne $baselineOutput) { throw "Analyzer output changed between benchmark runs" }
    $verdicts = @($result.endpoints | ForEach-Object { $_.verdict }) -join ","
    if ($i -ge $Warmups) {
        $times.Add($clock.Elapsed.TotalMilliseconds)
        $peakMib.Add($sampledPeak / 1MB)
    }
    $process.Dispose()
}

$sortedTimes = @($times | Sort-Object)
$median = $sortedTimes[[int][Math]::Floor(($sortedTimes.Count - 1) / 2)]
$p95 = $sortedTimes[[Math]::Min($sortedTimes.Count - 1, [int][Math]::Ceiling($sortedTimes.Count * 0.95) - 1)]
[pscustomobject]@{
    Config = $configPath
    Verdicts = $verdicts
    Runs = $Runs
    Warmups = $Warmups
    MedianMilliseconds = [Math]::Round($median, 2)
    P95Milliseconds = [Math]::Round($p95, 2)
    MaxSampledWorkingSetMiB = [Math]::Round(($peakMib | Measure-Object -Maximum).Maximum, 2)
    MemorySamplingIntervalMilliseconds = 10
} | ConvertTo-Json
