<#
.SYNOPSIS
    Collects portable performance evidence from the self-contained benchmarks.

.DESCRIPTION
    Runs each self-contained ignored benchmark in release mode
    (`cargo test --release --locked -p <crate> --lib <name> -- --ignored --nocapture`),
    captures its combined output and exit code, and emits one JSON object to
    stdout with the timestamp, git SHA, rustc version, OS, CPU name and every
    benchmark result. Benchmarks that need data outside the repository are
    listed under `skipped` by name and never run. No other tests are run.

    Progress goes to stderr so stdout stays pure JSON. Exits nonzero when any
    benchmark fails. Compatible with Windows PowerShell 5.1 and PowerShell 7.

.PARAMETER OutFile
    Also write the JSON object (UTF-8, no BOM) to this path.

.EXAMPLE
    pwsh -NoProfile -File tools/bench.ps1 -OutFile bench.json
#>
[CmdletBinding()]
param(
    [string]$OutFile
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$benchmarks = @(
    @{ Crate = 'larp-formats'; Name = 'imdct_throughput' },
    @{ Crate = 'larp-formats'; Name = 'xma_throughput' },
    @{ Crate = 'larp-gpu'; Name = 'benchmark_range_set_vs_rwlock' },
    @{ Crate = 'larp-gpu'; Name = 'benchmark_slotfree_cursor_vs_full_scan' },
    @{ Crate = 'larp-gpu'; Name = 'benchmark_watch_clean_guard_and_ahead_bsearch' }
)

# Ignored timing tests that read data outside the repository: never run here.
$skipped = @(
    [ordered]@{ crate = 'larp-formats'; name = 'walks_saved_streams'; reason = 'needs LARP_XMA_STREAMS outside the repository' },
    [ordered]@{ crate = 'larp-formats'; name = 'matches_a_reference_decoder'; reason = 'needs LARP_XMA_REFERENCE outside the repository' },
    [ordered]@{ crate = 'larp-gpu'; name = 'compare_catalog_peak'; reason = 'needs a private populated pipeline cache in LARP_LIST_BENCH_DIR' },
    [ordered]@{ crate = 'larp-gpu'; name = 'compare_listed_shader_resolution'; reason = 'needs a private populated pipeline cache in LARP_LIST_BENCH_DIR' }
)

function Write-Status([string]$Text) {
    [Console]::Error.WriteLine($Text)
}

# Runs a native command and returns its exit code and combined stdout/stderr.
# Native stderr becomes ErrorRecords under 2>&1, so errors must not stop here.
function Invoke-Captured([string]$Command, [string[]]$Arguments) {
    if (-not (Get-Command -Name $Command -CommandType Application -ErrorAction SilentlyContinue)) {
        return [ordered]@{ exit_code = -1; output = ('{0} not found on PATH' -f $Command) }
    }
    $saved = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $lines = & $Command @Arguments 2>&1 | ForEach-Object { $_.ToString() }
        $code = $LASTEXITCODE
    }
    catch {
        $lines = @($_.Exception.Message)
        $code = -1
    }
    finally {
        $ErrorActionPreference = $saved
    }
    return [ordered]@{ exit_code = $code; output = (@($lines) -join "`n") }
}

function Get-FirstLine([string]$Command, [string[]]$Arguments) {
    $result = Invoke-Captured $Command $Arguments
    if ($result.exit_code -ne 0) {
        return $null
    }
    return ($result.output -split "`n")[0].Trim()
}

function Get-OsName {
    if ($PSVersionTable.PSVersion.Major -lt 6 -or $IsWindows) {
        try {
            $os = Get-CimInstance -ClassName Win32_OperatingSystem
            return ('{0} {1} (build {2})' -f $os.Caption, $os.Version, $os.BuildNumber)
        }
        catch {
        }
    }
    return [System.Environment]::OSVersion.VersionString
}

function Get-CpuName {
    if ($PSVersionTable.PSVersion.Major -lt 6 -or $IsWindows) {
        try {
            return (Get-CimInstance -ClassName Win32_Processor | Select-Object -First 1).Name.Trim()
        }
        catch {
        }
        return $env:PROCESSOR_IDENTIFIER
    }
    if (Test-Path -LiteralPath '/proc/cpuinfo') {
        $model = Select-String -LiteralPath '/proc/cpuinfo' -Pattern '^model name\s*:\s*(.+)$' | Select-Object -First 1
        if ($model) {
            return $model.Matches[0].Groups[1].Value.Trim()
        }
    }
    return Get-FirstLine 'sysctl' @('-n', 'machdep.cpu.brand_string')
}

# Resolve -OutFile against the caller's directory before moving to the repository root.
$outPath = $null
if ($OutFile) {
    $outPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutFile)
}

$failed = 0
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $results = New-Object System.Collections.ArrayList
    foreach ($bench in $benchmarks) {
        $cargoArgs = @('test', '--release', '--locked', '-p', $bench.Crate, '--lib', $bench.Name, '--', '--ignored', '--nocapture')
        $command = 'cargo ' + ($cargoArgs -join ' ')
        Write-Status ('==> ' + $command)
        $run = Invoke-Captured 'cargo' $cargoArgs
        if ($run.exit_code -ne 0) {
            $failed++
            Write-Status ('FAIL {0} (exit {1})' -f $bench.Name, $run.exit_code)
        }
        else {
            Write-Status ('PASS {0}' -f $bench.Name)
        }
        [void]$results.Add([ordered]@{
            crate     = $bench.Crate
            name      = $bench.Name
            command   = $command
            exit_code = $run.exit_code
            output    = $run.output
        })
    }

    $report = [ordered]@{
        timestamp  = (Get-Date).ToUniversalTime().ToString('o')
        git_sha    = Get-FirstLine 'git' @('rev-parse', 'HEAD')
        rustc      = Get-FirstLine 'rustc' @('--version')
        os         = Get-OsName
        cpu        = Get-CpuName
        benchmarks = $results
        skipped    = $skipped
    }
    $json = ConvertTo-Json -InputObject $report -Depth 6

    if ($outPath) {
        [System.IO.File]::WriteAllText($outPath, $json, (New-Object System.Text.UTF8Encoding $false))
    }
    Write-Output $json
}
finally {
    Pop-Location
}

if ($failed -gt 0) {
    exit 1
}
exit 0
