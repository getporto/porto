$ErrorActionPreference = "Stop"

$useColor = (-not [Console]::IsOutputRedirected) -and (-not $env:NO_COLOR) -and ($env:TERM -ne "dumb")

function Write-Styled {
    param([string]$Text, [string]$Color = "White")
    if ($useColor) {
        Write-Host $Text -ForegroundColor $Color
    } else {
        Write-Host $Text
    }
}

function Write-Step {
    param([string]$Label, [string]$Message, [string]$Color)
    if ($useColor) {
        Write-Host -NoNewline '  ['
        Write-Host -NoNewline $Label -ForegroundColor $Color
        Write-Host -NoNewline '] '
        Write-Host $Message
    } else {
        Write-Host "  [$Label] $Message"
    }
}

function Write-Banner {
    $lines = @(
        '>>=========================<<',
        '||                  __     ||',
        '||   ___  ___  ____/ /____ ||',
        '||  / _ \/ _ \/ __/ __/ _ \||',
        '|| / .__/\___/_/  \__/\___/||',
        '||/_/                      ||',
        '>>=========================<<'
    )
    Write-Host ''
    foreach ($line in $lines) {
        Write-Styled $line "Cyan"
    }
    Write-Styled '        All packages. One port.' "DarkGray"
    Write-Host ''
}

Write-Banner
Write-Styled "Installing Porto" "White"

$repo = "getporto/porto"
$version = if ($env:PORTO_VERSION) { $env:PORTO_VERSION } else { "latest" }
if ($version -ne "latest") {
    if ($version -notmatch '^v?\d+\.\d+\.\d+$') {
        throw "PORTO_VERSION must be latest or vX.Y.Z (got: $version)"
    }
    if (-not $version.StartsWith("v")) {
        $version = "v$version"
    }
}

$architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
if ($architecture -ne [System.Runtime.InteropServices.Architecture]::X64) {
    throw "Unsupported Windows architecture: $architecture. Only Windows x64 is currently supported."
}

$target = "x86_64-pc-windows-msvc"
$asset = "porto-$target.zip"
$releaseLabel = if ($version -eq "latest") { "latest stable (GitHub Releases)" } else { $version }
$baseUrl = if ($version -eq "latest") {
    "https://github.com/$repo/releases/latest/download"
} else {
    "https://github.com/$repo/releases/download/$version"
}
$installDir = if ($env:PORTO_INSTALL_DIR) {
    $env:PORTO_INSTALL_DIR
} else {
    Join-Path $env:LOCALAPPDATA "Programs\Porto\bin"
}
$destination = Join-Path $installDir "porto.exe"

Write-Host ("  {0,-9} {1}" -f "Release", $releaseLabel)
Write-Host ("  {0,-9} {1}" -f "Platform", "Windows $architecture")
Write-Host ("  {0,-9} {1}" -f "Target", $target)
Write-Host ("  {0,-9} {1}" -f "Location", $destination)
Write-Host ""

$temp = Join-Path ([System.IO.Path]::GetTempPath()) ("porto-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $temp -Force | Out-Null
try {
    Write-Step ".." "Downloading $asset" "Cyan"
    Invoke-WebRequest -UseBasicParsing -Uri "$baseUrl/$asset" -OutFile (Join-Path $temp $asset)
    Write-Step ".." "Downloading SHA256SUMS" "Cyan"
    Invoke-WebRequest -UseBasicParsing -Uri "$baseUrl/SHA256SUMS" -OutFile (Join-Path $temp "SHA256SUMS")

    $expected = $null
    foreach ($line in Get-Content (Join-Path $temp "SHA256SUMS")) {
        $parts = $line -split '\s+'
        if ($parts.Length -ge 2 -and $parts[1] -eq $asset) {
            $expected = $parts[0]
            break
        }
    }
    if (-not $expected -or $expected -notmatch '^[0-9a-fA-F]{64}$') {
        throw "No valid checksum found for $asset in SHA256SUMS."
    }
    $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $temp $asset)).Hash
    if ($actual.ToLowerInvariant() -ne $expected.ToLowerInvariant()) {
        throw "Checksum verification failed for $asset."
    }
    Write-Step "OK" "Checksum verified" "Green"

    Expand-Archive -LiteralPath (Join-Path $temp $asset) -DestinationPath (Join-Path $temp "extract") -Force
    $binary = Join-Path $temp "extract\porto.exe"
    if (-not (Test-Path $binary)) {
        throw "Archive did not contain porto.exe."
    }
    Write-Step "OK" "Archive extracted" "Green"
    New-Item -ItemType Directory -Path $installDir -Force | Out-Null
    Copy-Item $binary $destination -Force
    Write-Step "OK" "Installed $destination" "Green"

    $versionLine = (& $destination --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $versionLine) {
        throw "Installed binary failed to run."
    }

    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = if ($userPath) { $userPath.Split(';') } else { @() }
    $pathUpdated = $false
    if ($entries -notcontains $installDir) {
        $newPath = if ($userPath) { "$userPath;$installDir" } else { $installDir }
        [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
        $pathUpdated = $true
    }

    Write-Host ""
    Write-Styled "  Porto is ready." "Green"
    Write-Host "  $versionLine"
    Write-Host ""
    Write-Host "  Try it:"
    Write-Host "    porto --help"
    Write-Host "    porto detect"
    Write-Host "    porto doctor"
    Write-Host "    porto integrate tailwindcss --dry-run"
    Write-Host ""
    Write-Host "  Documentation  https://github.com/getporto/porto#readme"

    if ($pathUpdated) {
        Write-Host ""
        Write-Step "!!" "$installDir was added to your user PATH. Restart your terminal to use porto." "Yellow"
    }
} finally {
    Remove-Item -Recurse -Force $temp -ErrorAction SilentlyContinue
}
