# springshot installer for Windows (Windows PowerShell 5.1 or PowerShell 7).
#
#   irm https://github.com/juanluisrto/springshot/releases/latest/download/install.ps1 | iex
#
# Downloads the release archive from
# https://github.com/juanluisrto/springshot/releases, checks its SHA-256
# against the release's SHA256SUMS, copies springshot.exe to
# %LOCALAPPDATA%\springshot\bin and adds that directory to your user PATH.
# No administrator rights are needed. Check the result with
# `springshot --version`.
#
# Environment:
#   SPRINGSHOT_VERSION       version to install, e.g. 0.1.0 or v0.1.0
#                            (default: the latest release)
#   SPRINGSHOT_INSTALL_DIR   where to put springshot.exe
#                            (default: %LOCALAPPDATA%\springshot\bin)
#   SPRINGSHOT_RELEASE_BASE  base URL of the releases, laid out like GitHub's:
#                            <base>/download/v<version>/<file>, and
#                            <base>/latest/download/<file> for the newest
#                            (default: https://github.com/juanluisrto/springshot/releases)
#
# The whole script is one function; the only call is on the last line, so a
# download that stops half way runs nothing.

function Install-Springshot {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # the progress bar makes downloads slow in 5.1

    $repo = 'juanluisrto/springshot'
    $target = 'x86_64-pc-windows-msvc'

    # Windows PowerShell 5.1 does not offer TLS 1.2 by default on old systems.
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    } catch { }

    # PROCESSOR_ARCHITEW6432 is set when a 32-bit PowerShell runs on 64-bit Windows.
    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
    switch ($arch) {
        'AMD64' { }
        'ARM64' { Write-Host 'Windows on ARM: installing the x64 build, which runs under emulation.' }
        default {
            throw "springshot install: unsupported CPU architecture '$arch' (there is a build for 64-bit Windows only). Build from source instead: https://github.com/$repo/blob/main/docs/INSTALL.md"
        }
    }

    $base = $env:SPRINGSHOT_RELEASE_BASE
    if (-not $base) { $base = "https://github.com/$repo/releases" }
    $base = $base.TrimEnd('/')

    $dir = $env:SPRINGSHOT_INSTALL_DIR
    if (-not $dir) {
        if (-not $env:LOCALAPPDATA) {
            throw 'springshot install: LOCALAPPDATA is not set; set SPRINGSHOT_INSTALL_DIR to choose where to install.'
        }
        $dir = Join-Path $env:LOCALAPPDATA 'springshot\bin'
    }

    $version = $env:SPRINGSHOT_VERSION
    if ($version) { $version = $version -replace '^v', '' }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("springshot-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $sums = Join-Path $tmp 'SHA256SUMS'
        $haveSums = $false
        if (-not $version) {
            # <base>/latest/download/SHA256SUMS redirects to that file of the
            # newest release; its lines name the archives,
            # "springshot-<version>-<target>.zip". No API call, so no token
            # and no rate limit. The archive is checked against this file below.
            try {
                Invoke-WebRequest -Uri "$base/latest/download/SHA256SUMS" -OutFile $sums -UseBasicParsing
            } catch {
                $failure = $_
                $status = 0
                try { $status = [int]$failure.Exception.Response.StatusCode } catch { }
                if ($status -ge 400) {
                    throw "springshot install: found no published release at $base (HTTP $status for latest/download/SHA256SUMS). Set SPRINGSHOT_VERSION to install a specific version, or build from source: https://github.com/$repo/blob/main/docs/INSTALL.md"
                }
                throw "springshot install: could not read $base/latest/download/SHA256SUMS ($($failure.Exception.Message)). A network problem, or no such repository or mirror. Set SPRINGSHOT_VERSION to skip this step."
            }
            $pattern = '^springshot-(.+)-' + [regex]::Escape($target) + '\.zip$'
            foreach ($line in Get-Content -LiteralPath $sums) {
                $parts = $line -split '\s+', 2
                if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -match $pattern) {
                    $version = $Matches[1]
                    break
                }
            }
            if (-not $version) {
                throw "springshot install: the latest release at $base lists no springshot-<version>-$target.zip in its SHA256SUMS. Set SPRINGSHOT_VERSION to install a specific version."
            }
            $haveSums = $true
        }
        if ($version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+[0-9A-Za-z.+-]*$') {
            throw "springshot install: '$version' does not look like a version (expected something like 0.1.0)."
        }

        $name = "springshot-$version-$target"
        $archive = "$name.zip"
        $url = "$base/download/v$version"

        Write-Host "Downloading springshot $version ($target)"
        $zip = Join-Path $tmp $archive
        try {
            Invoke-WebRequest -Uri "$url/$archive" -OutFile $zip -UseBasicParsing
        } catch {
            throw "springshot install: could not download $url/$archive ($($_.Exception.Message)). Is there a release $version? See https://github.com/$repo/releases"
        }
        if (-not $haveSums) {
            try {
                Invoke-WebRequest -Uri "$url/SHA256SUMS" -OutFile $sums -UseBasicParsing
            } catch {
                throw "springshot install: could not download $url/SHA256SUMS; refusing to install without a checksum."
            }
        }

        $want = $null
        foreach ($line in Get-Content -LiteralPath $sums) {
            $parts = $line -split '\s+', 2
            if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -eq $archive) {
                $want = $parts[0].ToLowerInvariant()
                break
            }
        }
        if (-not $want) {
            throw "springshot install: SHA256SUMS has no entry for $archive; refusing to install."
        }
        $got = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($got -ne $want) {
            throw "springshot install: checksum mismatch for $archive (expected $want, got $got). Nothing was installed."
        }
        Write-Host "Checksum OK (sha256 $got)"

        Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force
        $exe = Join-Path (Join-Path $tmp $name) 'springshot.exe'
        if (-not (Test-Path -LiteralPath $exe)) {
            throw "springshot install: $archive does not contain $name\springshot.exe"
        }

        # Check that it runs before anything is replaced.
        $reported = & $exe --version
        if ($LASTEXITCODE -ne 0) {
            throw 'springshot install: the downloaded springshot.exe does not run on this machine. Nothing was installed.'
        }

        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        $dest = Join-Path $dir 'springshot.exe'
        Copy-Item -LiteralPath $exe -Destination $dest -Force
        Write-Host "Installed $reported to $dest"
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }

    # Add the directory to the user PATH (not the machine's), once.
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @()
    if ($userPath) { $entries = $userPath -split ';' | Where-Object { $_ } }
    $onUserPath = $entries | Where-Object { $_.TrimEnd('\') -ieq $dir.TrimEnd('\') }
    if (-not $onUserPath) {
        [Environment]::SetEnvironmentVariable('Path', (@($entries) + $dir) -join ';', 'User')
        Write-Host "Added $dir to your user PATH. Terminals opened from now on will find springshot."
    }
    $onSessionPath = ($env:Path -split ';') | Where-Object { $_ -and ($_.TrimEnd('\') -ieq $dir.TrimEnd('\')) }
    if (-not $onSessionPath) {
        $env:Path = "$env:Path;$dir"
    }

    Write-Host ''
    Write-Host 'Try it:'
    Write-Host "    '{`"device`":`"iphone-17-pro`",`"items`":[`"mail`",`"safari`",`"photos`",`"maps`"]}' | springshot render - -o home.png"
    Write-Host '    springshot --help'
    Write-Host "Docs: https://github.com/$repo"
}

Install-Springshot
