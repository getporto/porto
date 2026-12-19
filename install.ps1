$ErrorActionPreference = "Stop"

$interactive = -not [Console]::IsOutputRedirected
$useColor = $interactive -and (-not $env:NO_COLOR) -and ($env:TERM -ne "dumb")
$startTime = [DateTime]::UtcNow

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
    Write-Host ""
    foreach ($line in $lines) {
        if ($useColor) {
            Write-Host $line -ForegroundColor Cyan
        } else {
            Write-Host $line
        }
    }
    if ($useColor) {
        Write-Host '        All packages. One port.' -ForegroundColor DarkGray
    } else {
        Write-Host '        All packages. One port.'
    }
    Write-Host ""
}

function Write-Section {
    param([string]$Step, [string]$Title)
    $text = "  [$Step] $Title"
    if ($useColor) {
        Write-Host $text -ForegroundColor Cyan
    } else {
        Write-Host $text
    }
}

function Write-Field {
    param([string]$Label, [string]$Value, [int]$Width = 19)
    $prefix = "    " + $Label.PadRight($Width)
    if ($useColor) {
        Write-Host -NoNewline $prefix -ForegroundColor DarkGray
        Write-Host $Value
    } else {
        Write-Host ($prefix + $Value)
    }
}

function Write-Ok {
    param([string]$Message)
    if ($useColor) {
        Write-Host -NoNewline "    "
        Write-Host -NoNewline "✓" -ForegroundColor Green
        Write-Host " $Message"
    } else {
        Write-Host "    ✓ $Message"
    }
}

function Write-Warn {
    param([string]$Message)
    if ($useColor) {
        Write-Host -NoNewline "    "
        Write-Host -NoNewline "!" -ForegroundColor Yellow
        Write-Host " $Message"
    } else {
        Write-Host "    ! $Message"
    }
}

function Write-ErrorLine {
    param([string]$Message)
    Write-Host ""
    if ($useColor) {
        Write-Host -NoNewline "  ✗ Error: " -ForegroundColor Red
        Write-Host $Message
    } else {
        Write-Host "  ✗ Error: $Message"
    }
}

function Fail {
    param([string]$Message)
    throw $Message
}

function Compare-PortoVersion {
    param([string]$Left, [string]$Right)
    $leftVersion = [System.Version]::Parse($Left)
    $rightVersion = [System.Version]::Parse($Right)
    if ($leftVersion -gt $rightVersion) { return 1 }
    if ($leftVersion -lt $rightVersion) { return -1 }
    return 0
}

function Show-ProgressBar {
    param(
        [long]$Downloaded,
        [long]$Total,
        [string]$Mode = "dynamic"
    )
    $width = 30
    $percent = if ($Total -gt 0) { [int](($Downloaded * 100) / $Total) } else { 0 }
    if ($percent -gt 100) { $percent = 100 }
    if ($percent -lt 0) { $percent = 0 }
    $filled = [int](($percent * $width) / 100)
    $bar = ("█" * $filled) + ("░" * ($width - $filled))
    if ($useColor) {
        if ($Mode -eq "static") {
            Write-Host -NoNewline "    "
            Write-Host -NoNewline "[$bar]" -ForegroundColor Cyan
            Write-Host -NoNewline (" {0,3}%" -f $percent)
            Write-Host ""
        } elseif ($Mode -eq "finish") {
            Write-Host -NoNewline "`r    "
            Write-Host -NoNewline "[$bar]" -ForegroundColor Cyan
            Write-Host -NoNewline (" {0,3}%" -f $percent)
            Write-Host ""
        } else {
            Write-Host -NoNewline "`r    "
            Write-Host -NoNewline "[$bar]" -ForegroundColor Cyan
            Write-Host -NoNewline (" {0,3}%" -f $percent)
        }
    } else {
        if ($Mode -eq "dynamic") {
            Write-Host -NoNewline ("`r    [{0}] {1,3}%" -f $bar, $percent)
        } else {
            Write-Host ("    [{0}] {1,3}%" -f $bar, $percent)
        }
    }
}

function Invoke-Download {
    param(
        [string]$Url,
        [string]$Destination,
        [bool]$ShowProgress
    )
    $request = [System.Net.HttpWebRequest]::Create($Url)
    $request.UserAgent = "porto-installer"
    $request.AllowAutoRedirect = $true
    $request.MaximumAutomaticRedirections = 10
    $request.Timeout = 30000
    $request.ReadWriteTimeout = 300000
    $response = $request.GetResponse()
    try {
        $total = $response.ContentLength
        $inputStream = $response.GetResponseStream()
        $outputStream = [System.IO.File]::Create($Destination)
        try {
            $buffer = New-Object byte[] 65536
            $downloaded = [long]0
            $lastShown = [DateTime]::MinValue
            while (($read = $inputStream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $outputStream.Write($buffer, 0, $read)
                $downloaded += $read
                if ($ShowProgress -and $interactive -and $total -gt 0) {
                    $now = [DateTime]::UtcNow
                    if (($now - $lastShown).TotalMilliseconds -ge 100) {
                        Show-ProgressBar -Downloaded $downloaded -Total $total -Mode "dynamic"
                        $lastShown = $now
                    }
                }
            }
            $outputStream.Flush()
        } finally {
            $outputStream.Dispose()
            $inputStream.Dispose()
        }
        if ($total -gt 0 -and $downloaded -ne $total) {
            Fail "Download incomplete: received $downloaded of $total bytes."
        }
        if ($ShowProgress -and $total -gt 0) {
            if ($interactive) {
                Show-ProgressBar -Downloaded $total -Total $total -Mode "finish"
            } else {
                Show-ProgressBar -Downloaded $total -Total $total -Mode "static"
            }
        }
    } finally {
        $response.Dispose()
    }
}

$temp = $null
$exitCode = 0

try {
    Write-Banner

    if ($PSVersionTable.PSEdition -eq "Desktop") {
        try {
            [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.SecurityProtocolType]::Tls12
        } catch {
        }
    }

    $repo = "getporto/porto"
    $version = if ($env:PORTO_VERSION) { $env:PORTO_VERSION } else { "latest" }
    $targetTag = $null
    if ($version -ne "latest") {
        if ($version -notmatch '^v?\d+\.\d+\.\d+$') {
            Fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)"
        }
        if (-not $version.StartsWith("v")) {
            $version = "v$version"
        }
        $targetTag = $version
    }

    $architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    if ($architecture -ne [System.Runtime.InteropServices.Architecture]::X64) {
        Fail "Unsupported Windows architecture: $architecture. Only Windows x64 is currently supported."
    }

    $installDir = if ($env:PORTO_INSTALL_DIR) {
        $env:PORTO_INSTALL_DIR
    } else {
        Join-Path $env:LOCALAPPDATA "Programs\Porto\bin"
    }
    $destination = Join-Path $installDir "porto.exe"

    if (-not $targetTag) {
        try {
            $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" -Headers @{ Accept = "application/vnd.github+json"; "User-Agent" = "porto-installer" }
        } catch {
            Fail "Could not determine the latest Porto release: $($_.Exception.Message)"
        }
        $candidateTag = [string]$release.tag_name
        if ($candidateTag -notmatch '^v?\d+\.\d+\.\d+$') {
            Fail "Could not determine a valid latest Porto release tag."
        }
        if (-not $candidateTag.StartsWith("v")) {
            $candidateTag = "v$candidateTag"
        }
        $targetTag = $candidateTag
    }
    $targetVersion = $targetTag.TrimStart("v")

    $target = "x86_64-pc-windows-msvc"
    $asset = "porto-$target.zip"
    $baseUrl = "https://github.com/$repo/releases/download/$targetTag"

    $existingPath = $null
    if (Test-Path -LiteralPath $destination -PathType Leaf) {
        $existingPath = $destination
    } else {
        $portoCommand = Get-Command porto -ErrorAction SilentlyContinue
        if ($portoCommand) {
            $candidatePath = if ($portoCommand.Source) { $portoCommand.Source } else { $portoCommand.Path }
            if ($candidatePath -and (Test-Path -LiteralPath $candidatePath -PathType Leaf)) {
                $existingPath = $candidatePath
            }
        }
    }
    $installedVersion = $null
    if ($existingPath) {
        try {
            $installedLine = (& $existingPath --version 2>&1 | Out-String).Trim()
            if ($LASTEXITCODE -eq 0 -and $installedLine -match '^porto\s+v?(\d+\.\d+\.\d+)$') {
                $installedVersion = $Matches[1]
            }
        } catch {
        }
    }

    Write-Section "01/04" "Detecting environment"
    Write-Field "Architecture" "x86_64"
    Write-Field "Target" $target
    Write-Field "Install directory" $installDir
    if ($installedVersion) {
        Write-Field "Installed" "v$installedVersion ($existingPath)"
    } elseif ($existingPath) {
        Write-Field "Installed" "unknown version ($existingPath)"
    } else {
        Write-Field "Installed" "not installed"
    }
    Write-Field "Target version" $targetTag
    Write-Field "Release channel" "Stable"
    Write-Ok "Environment detected successfully"
    Write-Host ""

    $action = "install"
    $actionTitle = "Installing Porto"
    $previousVersion = $null
    $upToDate = $false
    if ($installedVersion) {
        $versionCmp = Compare-PortoVersion -Left $installedVersion -Right $targetVersion
        if ($versionCmp -ge 0) {
            if ($versionCmp -eq 0) {
                Write-Ok "Porto v$installedVersion is already installed at $existingPath. Nothing to do."
            } else {
                Write-Ok "Installed Porto v$installedVersion is newer than v$targetVersion. Nothing to do."
            }
            $upToDate = $true
        } else {
            $action = "update"
            $actionTitle = "Updating Porto"
            $previousVersion = $installedVersion
            Write-Ok "Update available: v$installedVersion -> v$targetVersion"
        }
    } elseif ($existingPath) {
        Write-Ok "Existing Porto binary at $existingPath has an unknown version; installing v$targetVersion"
    } else {
        Write-Ok "No existing Porto installation detected"
    }
    Write-Host ""

    if (-not $upToDate) {
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("porto-install-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $temp -Force | Out-Null

    Write-Section "02/04" "Downloading Porto"
    if ($useColor) {
        Write-Host "    Fetching release from GitHub..." -ForegroundColor DarkGray
    } else {
        Write-Host "    Fetching release from GitHub..."
    }
    Invoke-Download -Url "$baseUrl/$asset" -Destination (Join-Path $temp $asset) -ShowProgress $true
    Invoke-WebRequest -UseBasicParsing -Uri "$baseUrl/SHA256SUMS" -OutFile (Join-Path $temp "SHA256SUMS")
    Write-Ok "Download completed"
    Write-Host ""

    Write-Section "03/04" "Verifying integrity"
    $expected = $null
    foreach ($line in Get-Content (Join-Path $temp "SHA256SUMS")) {
        $parts = $line -split '\s+'
        if ($parts.Length -ge 2 -and $parts[1] -eq $asset) {
            $expected = $parts[0]
            break
        }
    }
    if (-not $expected -or $expected -notmatch '^[0-9a-fA-F]{64}$') {
        Fail "No valid checksum found for $asset in SHA256SUMS."
    }
    $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $temp $asset)).Hash
    if ($actual.ToLowerInvariant() -ne $expected.ToLowerInvariant()) {
        Fail "Checksum verification failed for $asset."
    }
    Write-Ok "SHA-256 checksum verified"

    Expand-Archive -LiteralPath (Join-Path $temp $asset) -DestinationPath (Join-Path $temp "extract") -Force
    $binary = Join-Path $temp "extract\porto.exe"
    if (-not (Test-Path -LiteralPath $binary)) {
        Fail "Archive did not contain porto.exe."
    }
    Write-Ok "Release archive extracted"
    Write-Host ""

    Write-Section "04/04" "$actionTitle"
    New-Item -ItemType Directory -Path $installDir -Force | Out-Null
    Copy-Item -LiteralPath $binary -Destination $destination -Force
    if (-not (Test-Path -LiteralPath $destination -PathType Leaf)) {
        Fail "Porto binary was not installed at $destination."
    }
    Write-Ok "Binary installed"
    Write-Ok "Executable permissions configured"

    $versionLine = (& $destination --version 2>&1 | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not $versionLine) {
        Fail "Installed binary failed to run."
    }
    $reportedVersion = $versionLine -replace '^porto\s+', ''
    $reportedVersion = $reportedVersion.TrimStart("v")
    if ($reportedVersion -ne $targetVersion) {
        Fail "Installed Porto reported v$reportedVersion, expected v$targetVersion."
    }
    $displayVersion = "v$reportedVersion"
    if ($existingPath -and $existingPath -ne $destination) {
        Write-Warn "Existing binary at $existingPath was not replaced; ensure $installDir is earlier in PATH."
    }

    $currentPathEntries = @()
    if ($env:Path) {
        $currentPathEntries = $env:Path.Split(';') | ForEach-Object { $_.Trim().TrimEnd('\') }
    }
    $inPath = $currentPathEntries -contains $installDir.TrimEnd('\')

    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $entries = if ($userPath) { $userPath.Split(';') } else { @() }
    $pathUpdated = $false
    if ($entries -notcontains $installDir) {
        $newPath = if ($userPath) { "$userPath;$installDir" } else { $installDir }
        [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
        $pathUpdated = $true
    }

    if ($inPath) {
        Write-Ok "Installation directory found in PATH"
    } else {
        Write-Warn "Installation directory is not in PATH"
    }
    Write-Ok "Porto $displayVersion is ready"
    Write-Host ""

    $successText = if ($action -eq "update") {
        "  ✓ PORTO UPDATED SUCCESSFULLY                  "
    } else {
        "  ✓ PORTO INSTALLED SUCCESSFULLY                "
    }
    if ($useColor) {
        Write-Host "  ╭────────────────────────────────────────────────╮" -ForegroundColor Green
        Write-Host -NoNewline "  │" -ForegroundColor Green
        Write-Host -NoNewline $successText -ForegroundColor Green
        Write-Host "│" -ForegroundColor Green
        Write-Host "  ╰────────────────────────────────────────────────╯" -ForegroundColor Green
    } else {
        Write-Host "  ╭────────────────────────────────────────────────╮"
        Write-Host "  │$successText│"
        Write-Host "  ╰────────────────────────────────────────────────╯"
    }

    $elapsed = [math]::Round(([DateTime]::UtcNow - $startTime).TotalSeconds, 1)
    if ($previousVersion) {
        Write-Field "Previous" "v$previousVersion" -Width 14
    }
    Write-Field "Version" $displayVersion -Width 14
    Write-Field "Location" $destination -Width 14
    Write-Field "Privileges" "No root required" -Width 14
    Write-Field "Time elapsed" ("{0}s" -f $elapsed) -Width 14

    if (-not $inPath) {
        Write-Host ""
        Write-Warn "$installDir is not on your PATH."
        if ($pathUpdated) {
            Write-Host "      It was added to your user PATH. Restart your terminal to use porto."
        } else {
            Write-Host "      Add it to your PATH, then restart your terminal."
        }
    }

    Write-Host ""
    if ($useColor) {
        Write-Host "  Get started" -ForegroundColor White
    } else {
        Write-Host "  Get started"
    }

    $commands = @(
        @{ Command = "porto --help"; Description = "Explore commands" },
        @{ Command = "porto detect"; Description = "Discover your stack" },
        @{ Command = "porto doctor"; Description = "Check your environment" },
        @{ Command = "porto search tailwind"; Description = "Search integration recipes" }
    )
    foreach ($item in $commands) {
        $line = "    " + $item.Command.PadRight(34) + $item.Description
        if ($useColor) {
            Write-Host -NoNewline ("    " + $item.Command.PadRight(34)) -ForegroundColor Cyan
            Write-Host $item.Description -ForegroundColor DarkGray
        } else {
            Write-Host $line
        }
    }
    if ($useColor) {
        Write-Host "    porto integrate tailwindcss --dry-run" -ForegroundColor Cyan
        Write-Host "    Preview a package integration" -ForegroundColor DarkGray
    } else {
        Write-Host "    porto integrate tailwindcss --dry-run"
        Write-Host "    Preview a package integration"
    }

    Write-Host ""
    if ($useColor) {
        Write-Host "  ──────────────────────────────────────────────────" -ForegroundColor DarkGray
        Write-Host "  Join the Porto community"
        Write-Host -NoNewline "    Website   " -ForegroundColor DarkGray
        Write-Host "https://getporto.dev" -ForegroundColor Blue
        Write-Host -NoNewline "    GitHub    " -ForegroundColor DarkGray
        Write-Host "https://github.com/getporto/porto" -ForegroundColor Blue
        Write-Host -NoNewline "    Issues    " -ForegroundColor DarkGray
        Write-Host "https://github.com/getporto/porto/issues" -ForegroundColor Blue
    } else {
        Write-Host "  ──────────────────────────────────────────────────"
        Write-Host "  Join the Porto community"
        Write-Host "    Website   https://getporto.dev"
        Write-Host "    GitHub    https://github.com/getporto/porto"
        Write-Host "    Issues    https://github.com/getporto/porto/issues"
    }

    Write-Host ""
    if ($useColor) {
        Write-Host "  ★ Enjoying Porto? Give us a star on GitHub!" -ForegroundColor Yellow
        Write-Host "  Open source · MIT License · Built with Rust" -ForegroundColor DarkGray
        Write-Host ""
        Write-Host "  Welcome aboard, developer." -ForegroundColor Cyan
        Write-Host "  Your next integration starts here." -ForegroundColor DarkGray
    } else {
        Write-Host "  ★ Enjoying Porto? Give us a star on GitHub!"
        Write-Host "  Open source · MIT License · Built with Rust"
        Write-Host ""
        Write-Host "  Welcome aboard, developer."
        Write-Host "  Your next integration starts here."
    }
    Write-Host ""
    }
} catch {
    Write-ErrorLine $_.Exception.Message
    $exitCode = 1
} finally {
    if ($temp -and (Test-Path -LiteralPath $temp)) {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
if ($exitCode -ne 0) {
    exit $exitCode
}
