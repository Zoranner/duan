$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

function Invoke-Cargo {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$Arguments
    )

    Write-Host ""
    Write-Host "==> cargo $($Arguments -join ' ')"
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $($Arguments -join ' ') failed with exit code $LASTEXITCODE"
    }
}

Push-Location $repoRoot
try {
    Invoke-Cargo @("fmt", "--all", "--", "--check")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "scenario")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "macros,packages")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "execution")
    Invoke-Cargo @("clippy", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings")
    Invoke-Cargo @("test", "--workspace", "--all-targets", "--all-features")
    Invoke-Cargo @("doc", "--workspace", "--no-deps")
}
finally {
    Pop-Location
}
