$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

function Invoke-Duan {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$Arguments
    )

    Write-Host ""
    Write-Host "==> duan $($Arguments -join ' ')"
    $output = & cargo run --quiet -p duan-cli -- @Arguments 2>&1
    $exitCode = $LASTEXITCODE
    $text = ($output | ForEach-Object { $_.ToString() }) -join [Environment]::NewLine
    if ($exitCode -ne 0) {
        throw "duan $($Arguments -join ' ') failed with exit code $exitCode`n$text"
    }

    return $text
}

Push-Location $repoRoot
try {
    foreach ($name in @("free-fall", "naval-combat")) {
        $scenario = Join-Path $repoRoot "examples/scenarios/$name/scenario.duan"
        $runnerDir = Join-Path $repoRoot "examples/scenarios/$name/.duan/build/runner"

        Invoke-Duan @("validate", $scenario) | Out-Null
        Invoke-Duan @("generate", $scenario, "--runner-dir", $runnerDir) | Out-Null
        Invoke-Duan @("build", $scenario, "--runner-dir", $runnerDir) | Out-Null
        $runOutput = Invoke-Duan @("run", $scenario, "--runner-dir", $runnerDir)

        if ($runOutput -notmatch "status:\s*Executed") {
            throw "scenario $name did not report status: Executed`n$runOutput"
        }
    }
}
finally {
    Pop-Location
}
