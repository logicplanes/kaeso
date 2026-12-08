# Installs kaeso, the command for every Kaeso instance you use, on Windows:
#
#   irm https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.ps1 | iex
#
# Run the saved file with -Help for the options. Running it again installs the newest release over the old one.
param(
  [string]$Version = $env:KAESO_CLI_VERSION,
  [string]$Dir = $env:KAESO_CLI_DIR,
  [switch]$Help
)

# Wrapped in a function so that a download cut off halfway runs nothing.
function Install-Kaeso {
  param([string]$Version, [string]$Dir, [switch]$Help)

  $ErrorActionPreference = 'Stop'
  # Windows PowerShell draws a progress bar that slows a download to a crawl.
  $ProgressPreference = 'SilentlyContinue'
  $releases = 'https://github.com/logicplanes/kaeso/releases'

  if ($Help) {
    Write-Output @"
Installs kaeso, the command for every Kaeso instance you use.

Usage: irm $releases/latest/download/install-cli.ps1 | iex
       .\install-cli.ps1 [-Version VERSION] [-Dir DIR]

  -Version VERSION  the release to install (default: the newest stable release)
  -Dir DIR          the folder to install into (default: %LOCALAPPDATA%\Programs\Kaeso\bin)
  -Help             show this help

Environment:
  KAESO_CLI_VERSION   the same as -Version
  KAESO_CLI_DIR       the same as -Dir
  KAESO_DOWNLOAD_URL  a copy of $releases to download from

Every download is checked against the SHA-256 the release lists in kaeso-checksums.txt before it is installed.
"@
    return
  }

  $base = if ($env:KAESO_DOWNLOAD_URL) { $env:KAESO_DOWNLOAD_URL.TrimEnd('/') } else { $releases }
  if ($base -notmatch '^(https://|http://(127\.0\.0\.1|localhost)[:/])') {
    throw "kaeso install: KAESO_DOWNLOAD_URL is `"$base`", which is no https address."
  }
  if (-not $Version) { $Version = 'latest' }
  $Version = $Version -replace '^v', ''
  if (-not $Dir) { $Dir = Join-Path $env:LOCALAPPDATA 'Programs\Kaeso\bin' }

  # A 32-bit or emulated PowerShell reports its own architecture; the system's is what counts.
  $machine = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
  try { $machine = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() } catch { }
  $target = switch -Regex ($machine) {
    '^(AMD64|X64)$' { 'x86_64-pc-windows-msvc'; break }
    '^ARM64$' { 'aarch64-pc-windows-msvc'; break }
    default { throw "kaeso install: kaeso has no download for $machine processors. https://docs.kaeso.app/cli/install shows how to build it from source." }
  }

  # Windows PowerShell 5.1 offers TLS 1.0 unless told otherwise, which GitHub refuses.
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

  $work = Join-Path ([IO.Path]::GetTempPath()) "kaeso-install-$([Guid]::NewGuid())"
  New-Item -ItemType Directory -Path $work | Out-Null
  try {
    $from = if ($Version -eq 'latest') { "$base/latest/download" } else { "$base/download/v$Version" }
    $checksums = Join-Path $work 'checksums'
    try {
      Invoke-WebRequest -UseBasicParsing -Uri "$from/kaeso-checksums.txt" -OutFile $checksums
    } catch {
      if ($Version -ne 'latest') { throw "kaeso install: There is no kaeso $Version to download. $releases lists every release." }
      throw "kaeso install: The download from $base failed. Check the connection and try again."
    }
    $line = Get-Content $checksums | Where-Object { $_ -match "^[0-9a-f]{64} [ *]kaeso-.+-$target\.zip$" } | Select-Object -First 1
    if (-not $line) { throw "kaeso install: This release has no kaeso for $target. $releases lists the downloads of every release." }
    $sum = $line.Substring(0, 64)
    $archive = $line.Substring(66)
    $found = $archive.Substring(6, $archive.Length - 6 - "-$target.zip".Length)

    Write-Output "==> Downloading kaeso $found for $target"
    $zip = Join-Path $work $archive
    try {
      Invoke-WebRequest -UseBasicParsing -Uri "$base/download/v$found/$archive" -OutFile $zip
    } catch {
      throw "kaeso install: The download of $archive failed. Check the connection and try again."
    }
    if ((Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant() -ne $sum) {
      throw "kaeso install: $archive is not the archive the release lists, so nothing was installed. Try again; a download can break on the way."
    }
    Expand-Archive -Path $zip -DestinationPath $work
    $binary = Join-Path $work "kaeso-$found-$target\kaeso.exe"
    if (-not (Test-Path $binary)) { throw "kaeso install: $archive holds no kaeso.exe, so nothing was installed." }
    & $binary --version | Out-Null
    if ($LASTEXITCODE -ne 0) {
      throw "kaeso install: kaeso $found for $target doesn't start on this machine, so nothing was installed. Report it at https://github.com/logicplanes/kaeso/issues."
    }

    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $installed = Join-Path $Dir 'kaeso.exe'
    $old = Join-Path $Dir '.kaeso-old.exe'
    # Windows refuses to overwrite a program that runs but lets it be renamed, so a kaeso that runs
    # steps aside; the next install or `kaeso upgrade` deletes it.
    Remove-Item -Force -ErrorAction SilentlyContinue $old
    if (Test-Path $installed) { Move-Item -Force $installed $old }
    Copy-Item -Force $binary $installed
    Remove-Item -Force -ErrorAction SilentlyContinue $old

    Write-Output "==> kaeso $found is installed at $installed"
    $user = [Environment]::GetEnvironmentVariable('Path', 'User')
    $folders = @($user -split ';' | Where-Object { $_ })
    if ($folders -notcontains $Dir) {
      [Environment]::SetEnvironmentVariable('Path', (($folders + $Dir) -join ';'), 'User')
      $env:Path = "$env:Path;$Dir"
      Write-Output ''
      Write-Output "$Dir was added to your PATH. Terminals you open from now on find kaeso."
    }
    Write-Output ''
    Write-Output 'Start with: kaeso login kaeso.example.com'
    Write-Output 'Update with: kaeso upgrade'
  } finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $work
  }
}

Install-Kaeso -Version $Version -Dir $Dir -Help:$Help
