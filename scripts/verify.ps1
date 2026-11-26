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
    & (Join-Path $PSScriptRoot "check-metadata.ps1")
    if ($LASTEXITCODE -ne 0) {
        throw "package metadata check failed with exit code $LASTEXITCODE"
    }
    Invoke-Cargo @("fmt", "--all", "--", "--check")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "scenario")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "macros,packages")
    Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "execution")
    Invoke-Cargo @("clippy", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings")
    Invoke-Cargo @("test", "--workspace", "--all-targets", "--all-features")
    $previousRustdocFlags = $env:RUSTDOCFLAGS
    try {
        $rustdocFlags = "-D warnings"
        if (-not [string]::IsNullOrWhiteSpace($previousRustdocFlags)) {
            $rustdocFlags = "$previousRustdocFlags $rustdocFlags"
        }
        $env:RUSTDOCFLAGS = $rustdocFlags
        Invoke-Cargo @("doc", "--workspace", "--no-deps")
    }
    finally {
        $env:RUSTDOCFLAGS = $previousRustdocFlags
    }
}
finally {
    Pop-Location
}
