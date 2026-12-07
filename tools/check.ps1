<#
.SYNOPSIS
    Fail-fast local and CI gate for the larp workspace.

.DESCRIPTION
    Runs, in order: workspace tests, clippy with warnings denied, the
    diagnostics feature check, the diag profile check, the PR #376 Windows
    PSO blob scoping test, and the release build. Prints one PASS/FAIL line
    per step and stops at the first failure with a nonzero exit code.
    `just check` runs the same commands in the same order.

    Compatible with Windows PowerShell 5.1 and PowerShell 7.

.PARAMETER SkipTests
    Skip the two `cargo test` steps.

.PARAMETER SkipBuild
    Skip the release build step.

.EXAMPLE
    pwsh -NoProfile -File tools/check.ps1
#>
[CmdletBinding()]
param(
    [switch]$SkipTests,
    [switch]$SkipBuild
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$steps = @(
    @{ Name = 'test'; Kind = 'test'; Args = @('test', '--workspace', '--locked') },
    @{ Name = 'test-shader-diagnostics'; Kind = 'test'; Args = @('test', '-p', 'larp-shader', '--features', 'diagnostics', '--locked') },
    @{ Name = 'clippy'; Kind = 'lint'; Args = @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings') },
    @{ Name = 'clippy-diagnostics'; Kind = 'lint'; Args = @('clippy', '--workspace', '--all-targets', '--features', 'diagnostics', '--locked', '--', '-D', 'warnings') },
    @{ Name = 'check-diagnostics'; Kind = 'check'; Args = @('check', '--workspace', '--features', 'diagnostics') },
    @{ Name = 'check-diag-profile'; Kind = 'check'; Args = @('check', '--profile', 'diag', '-p', 'larp', '--features', 'diagnostics') },
    @{ Name = 'pso-blob-scoping'; Kind = 'test'; Args = @('test', '-p', 'larp-gpu', '--lib', 'legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory') },
    @{ Name = 'build-release'; Kind = 'build'; Args = @('build', '--release', '-p', 'larp', '--locked') }
)

Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    foreach ($step in $steps) {
        if (($SkipTests -and $step.Kind -eq 'test') -or ($SkipBuild -and $step.Kind -eq 'build')) {
            Write-Output ('SKIP {0}' -f $step.Name)
            continue
        }

        Write-Host ('==> cargo {0}' -f ($step.Args -join ' '))
        $cargoArgs = $step.Args
        try {
            & cargo @cargoArgs
            $code = $LASTEXITCODE
        }
        catch {
            Write-Host $_.Exception.Message
            $code = -1
        }

        if ($code -ne 0) {
            Write-Output ('FAIL {0} (exit {1})' -f $step.Name, $code)
            exit 1
        }
        Write-Output ('PASS {0}' -f $step.Name)
    }
}
finally {
    Pop-Location
}

exit 0
