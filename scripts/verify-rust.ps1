param(
    [switch]$ListPackages
)

$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")

$matrixPath = Join-Path $PSScriptRoot "packages.json"
if (-not (Test-Path $matrixPath)) {
    throw "Missing package matrix at $matrixPath"
}

$matrix = Get-Content $matrixPath -Raw | ConvertFrom-Json
$packages = @($matrix.packages | ForEach-Object {
    @{
        Name = $_.name
        Path = $_.path
        TestArgs = @($_.test)
        Doc = [bool]$_.doc
    }
})

if ($packages.Count -eq 0) {
    throw "Package matrix is empty: $matrixPath"
}

$configuredPaths = @($packages | ForEach-Object { $_.Path })
$discoveredPaths = @()

foreach ($directory in Get-ChildItem (Join-Path $repoRoot "packages") -Directory) {
    if (Test-Path (Join-Path $directory.FullName "Cargo.toml")) {
        $discoveredPaths += "packages/$($directory.Name)"
    }
}

foreach ($cargoFile in Get-ChildItem (Join-Path $repoRoot "examples/packages") -Recurse -File -Filter "Cargo.toml") {
    $relative = $cargoFile.FullName.Substring($repoRoot.Path.Length + 1).Replace('\', '/')
    $parent = Split-Path $relative -Parent
    $discoveredPaths += $parent.Replace('\', '/')
}

$missingFromMatrix = @($discoveredPaths | Where-Object { $_ -notin $configuredPaths })
$missingFromDisk = @($configuredPaths | Where-Object { $_ -notin $discoveredPaths })
if ($missingFromMatrix.Count -gt 0 -or $missingFromDisk.Count -gt 0) {
    throw "Package matrix drift. Not in matrix: $($missingFromMatrix -join ', '); not on disk: $($missingFromDisk -join ', ')"
}

if ($ListPackages) {
    foreach ($package in $packages) {
        Write-Output "$($package.Name) $($package.Path)"
    }
    exit 0
}

function Invoke-Cargo {
    param(
        [Parameter(Mandatory = $true)]
        [string]$PackageName,
        [Parameter(Mandatory = $true)]
        [string]$PackagePath,
        [Parameter(Mandatory = $true)]
        [string[]]$Arguments
    )

    Write-Host ""
    Write-Host "==> $PackageName :: cargo $($Arguments -join ' ')"
    Push-Location $PackagePath
    try {
        & cargo @Arguments
        if ($LASTEXITCODE -ne 0) {
            throw "cargo $($Arguments -join ' ') failed in $PackagePath with exit code $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }
}

foreach ($package in $packages) {
    $packagePath = Join-Path $repoRoot $package.Path
    if (-not (Test-Path (Join-Path $packagePath "Cargo.toml"))) {
        throw "Missing Cargo.toml for $($package.Name) at $($package.Path)"
    }

    Invoke-Cargo $package.Name $packagePath @("fmt", "--all", "--", "--check")
    Invoke-Cargo $package.Name $packagePath @("clippy", "--all-targets", "--all-features", "--", "-D", "warnings")
    Invoke-Cargo $package.Name $packagePath $package.TestArgs
    Invoke-Cargo $package.Name $packagePath @("build", "--all-targets", "--all-features")
    if ($package.Doc) {
        Invoke-Cargo $package.Name $packagePath @("doc", "--all-features", "--no-deps")
    }
}
