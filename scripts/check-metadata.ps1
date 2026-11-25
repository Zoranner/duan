$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$publishable = @("duan", "duan-macros", "duan-cli")

Push-Location $repoRoot
try {
    $json = (& cargo metadata --no-deps --format-version 1) -join "`n"
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata failed with exit code $LASTEXITCODE"
    }
    $metadata = $json | ConvertFrom-Json
}
finally {
    Pop-Location
}

$problems = @()
foreach ($name in $publishable) {
    $package = $metadata.packages | Where-Object { $_.name -eq $name } | Select-Object -First 1
    if (-not $package) {
        $problems += "publishable package is missing from the workspace: $name"
        continue
    }
    foreach ($field in @("license", "repository", "rust_version")) {
        if ([string]::IsNullOrWhiteSpace([string]$package.$field)) {
            $problems += "$name is missing $field"
        }
    }
    $packageDir = Split-Path -Parent $package.manifest_path
    if (-not (Test-Path (Join-Path $packageDir "LICENSE"))) {
        $problems += "$name is missing LICENSE"
    }
}
if (-not (Test-Path (Join-Path $repoRoot "LICENSE"))) {
    $problems += "repository root is missing LICENSE"
}

if ($problems.Count -gt 0) {
    foreach ($problem in $problems) {
        Write-Host "metadata: $problem"
    }
    exit 1
}

Write-Host "package metadata: $($publishable -join ', ') ok"
