[CmdletBinding()]
param(
    [string]$Toolchain = "+1.96",
    [string]$Configuration = "release",
    [string]$DistDir,
    [string]$InstallGameRoot,
    [switch]$SkipTests,
    [switch]$SkipSmoke
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
if ([string]::IsNullOrWhiteSpace($DistDir)) {
    $DistDir = Join-Path $RepoRoot "dist"
}
$DistDir = [System.IO.Path]::GetFullPath($DistDir)

function Invoke-Step {
    param(
        [string]$Name,
        [scriptblock]$Action
    )
    Write-Host "==> $Name"
    $global:LASTEXITCODE = 0
    & $Action
    if ($global:LASTEXITCODE -ne 0) {
        throw "$Name failed with exit code $global:LASTEXITCODE"
    }
}

function Clear-InstalledSdkPackage {
    param([string]$InstallSdkDir)

    if (-not (Test-Path -LiteralPath $InstallSdkDir -PathType Container)) {
        return
    }

    $PreservedNames = @()
    Get-ChildItem -LiteralPath $InstallSdkDir -Force | ForEach-Object {
        if ($PreservedNames -notcontains $_.Name) {
            Remove-Item -LiteralPath $_.FullName -Recurse -Force
        }
    }
}

Push-Location $RepoRoot
try {
    Invoke-Step "generate costume data" {
        python scripts\generate-costume-data.py
    }

    if (-not $SkipTests) {
        Invoke-Step "cargo fmt" {
            cargo $Toolchain fmt --manifest-path Cargo.toml --check
        }
        Invoke-Step "cargo clippy" {
            cargo $Toolchain clippy --manifest-path Cargo.toml --all-targets -- -D warnings
        }
        Invoke-Step "cargo test" {
            cargo $Toolchain test --manifest-path Cargo.toml
        }
    }

    Invoke-Step "cargo build $Configuration" {
        cargo $Toolchain build --manifest-path Cargo.toml --$Configuration
    }

    Invoke-Step "package dist" {
        cargo $Toolchain run --manifest-path Cargo.toml --bin ltsdk-package --$Configuration -- $DistDir
    }

    if (-not $SkipSmoke) {
        Invoke-Step "smoke packaged dist" {
            cargo $Toolchain run --manifest-path Cargo.toml --bin ltsdk-smoke-loader --$Configuration -- $DistDir
        }
    }

    if (-not [string]::IsNullOrWhiteSpace($InstallGameRoot)) {
        $GameRoot = [System.IO.Path]::GetFullPath($InstallGameRoot)
        if (-not (Test-Path -LiteralPath $GameRoot -PathType Container)) {
            throw "game root does not exist: $GameRoot"
        }
        $PackagedSdkDir = Join-Path $DistDir "plugins\sdk"
        $InstallSdkDir = Join-Path $GameRoot "plugins\sdk"
        New-Item -ItemType Directory -Force -Path $InstallSdkDir | Out-Null
        Invoke-Step "clean installed plugins/sdk package files" {
            Clear-InstalledSdkPackage $InstallSdkDir
        }
        Invoke-Step "drop packaged runtime state" {
            Remove-Item -LiteralPath (Join-Path $PackagedSdkDir "ltsdk2.log") -Force -ErrorAction SilentlyContinue
            Remove-Item -LiteralPath (Join-Path $PackagedSdkDir ".ltsdk-cache") -Recurse -Force -ErrorAction SilentlyContinue
        }
        Invoke-Step "install plugins/sdk" {
            Copy-Item -Path (Join-Path $PackagedSdkDir "*") -Destination $InstallSdkDir -Recurse -Force
        }
        Write-Host "installed LTSDK-2.0 to $InstallSdkDir"
    }

    Write-Host "next DLL ready: $(Join-Path $DistDir 'plugins\sdk\sdk.dll')"
}
finally {
    Pop-Location
}
