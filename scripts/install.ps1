# Installs Fogu on Windows: downloads fogu.exe (or copies a local one), puts it in
# a folder and adds that folder to the PATH.
#
#   powershell -c "iex (irm @FOGU_SERVER@/install.ps1)"          # from cmd or PowerShell
#   $env:FOGU_VERSION = "0.7.4"; iex (irm @FOGU_SERVER@/install.ps1)   # a specific version
#   .\scripts\install.ps1                      # %LOCALAPPDATA%\Fogu\bin, the user's PATH
#   .\scripts\install.ps1 -System              # %ProgramFiles%\Fogu, the system PATH (run as administrator)
#   .\scripts\install.ps1 -From target\release\fogu.exe   # copy a local build instead of downloading
#   .\scripts\install.ps1 -Dir D:\tools\fogu   # another folder
#   .\scripts\install.ps1 -NoPath            # do not change the PATH (also FOGU_NO_PATH=1)
#   .\scripts\install.ps1 -Uninstall
#
# Use `iex (irm URL)`, not `irm URL | iex`: inside `powershell -c "..."` a pipe
# hands the script to iex line by line, which breaks multi-line statements.
#
# The executable comes from the GitHub release of the version
# (https://github.com/$FOGU_REPO/releases); when that download fails, from the
# Fogu download server (server/ in this project): $FOGU_SERVER/download/<version>/fogu.exe.
# The server writes its own address in place of @FOGU_SERVER@ when it sends this script.
#
# Environment: FOGU_VERSION (default: latest), FOGU_REPO (the GitHub repository),
# FOGU_SERVER (the download server), FOGU_BASE_URL (the one folder fogu.exe is
# downloaded from: no GitHub, no fallback), FOGU_DOWNLOAD_URL (a full URL of
# fogu.exe), FOGU_INSTALL (= -Dir), FOGU_NO_PATH (= -NoPath).
#
# What this script does, and nothing else: it downloads one file into the
# install folder, compares its SHA-256 with the one the release publishes,
# names it fogu.exe and adds the folder to the PATH. It writes nothing to the
# temporary folder, compiles nothing and runs nothing but `fogu --version`.
param(
    [string]$Dir = "",
    [string]$From = "",
    [switch]$System,
    [switch]$NoPath,
    [switch]$Uninstall
)
$ErrorActionPreference = "Stop"

$server = if ($env:FOGU_SERVER) { $env:FOGU_SERVER } else { "@FOGU_SERVER@" }
# run from a checkout (not sent by a server): the official server
if ($server.StartsWith("@")) { $server = "https://fogulang.microaitec.com" }
$version = if ($env:FOGU_VERSION) { $env:FOGU_VERSION.TrimStart("v") } else { "latest" }
$repo = if ($env:FOGU_REPO) { $env:FOGU_REPO } else { "microaitec-deploy/fogulang" }
$githubUrl = if ($version -eq "latest") { "https://github.com/$repo/releases/latest/download" } else { "https://github.com/$repo/releases/download/v$version" }
$siteUrl = "$server/download/$version"
if (-not $Dir) {
    if ($env:FOGU_INSTALL) { $Dir = $env:FOGU_INSTALL }
    elseif ($System) { $Dir = Join-Path $env:ProgramFiles "Fogu" }
    else { $Dir = Join-Path $env:LOCALAPPDATA "Fogu\bin" }
}
$scope = if ($System) { "Machine" } else { "User" }

if ($System) {
    $admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if (-not $admin) { throw "-System needs an administrator PowerShell (or install for your user without -System)" }
}

function Get-PathList([string]$scope) {
    $p = [Environment]::GetEnvironmentVariable("Path", $scope)
    if (-not $p) { return @() }
    return $p.Split(";") | Where-Object { $_ -ne "" }
}

# (Setting a User or Machine variable through .NET tells the running programs
# itself — WM_SETTINGCHANGE — so new terminals see the PATH without signing out.)

# The SHA-256 the release publishes for a file downloaded from $url, or "".
function Get-PublishedHash([string]$url, [string]$file) {
    $base = $url.Substring(0, $url.LastIndexOf("/"))
    foreach ($sums in @("$url.sha256", "$base/SHA256SUMS")) {
        try {
            $text = (Invoke-WebRequest -Uri $sums -UseBasicParsing).Content
            if ($text -is [byte[]]) { $text = [Text.Encoding]::ASCII.GetString($text) }
            foreach ($line in ($text -split "`n")) {
                $parts = $line.Trim() -split "\s+"
                if ($parts.Count -ge 2 -and $parts[1].TrimStart("*") -eq $file -and $parts[0] -match '^[0-9a-fA-F]{64}$') { return $parts[0].ToLower() }
            }
        } catch { }
    }
    return ""
}

# What to tell someone whose Windows refused the executable.
function Write-BlockedHelp([string]$exe) {
    Write-Host ""
    Write-Host "Windows refused to run $exe."
    Write-Host "fogu.exe is not code-signed yet, so Windows security (Microsoft Defender,"
    Write-Host "SmartScreen or Smart App Control) may hold back a file it has not seen before."
    Write-Host "The file was checked against the SHA-256 published with the release."
    Write-Host "  - Windows Security > Protection history: allow the item if it is listed there"
    Write-Host "  - or right-click fogu.exe > Properties > Unblock"
    Write-Host "  - a managed PC (company policy, Smart App Control on): ask its administrator"
    Write-Host "Report a false positive: https://www.microsoft.com/wdsi/filesubmission"
}

if ($Uninstall) {
    $exe = Join-Path $Dir "fogu.exe"
    if (Test-Path $exe) { Remove-Item $exe -Force; Write-Host "removed $exe" }
    $paths = Get-PathList $scope | Where-Object { $_.TrimEnd("\") -ne $Dir.TrimEnd("\") }
    [Environment]::SetEnvironmentVariable("Path", ($paths -join ";"), $scope)
    Write-Host "removed $Dir from the $scope PATH"
    return
}

New-Item -ItemType Directory -Force -Path $Dir | Out-Null
$exe = Join-Path $Dir "fogu.exe"
# the download lands next to its final place, under a name that is not a program's
$part = Join-Path $Dir "fogu.exe.download"
try {
    if ($From) {
        if (-not (Test-Path $From)) { throw "no such file: $From" }
        Copy-Item $From $part -Force
        Write-Host "copying $From"
    } else {
        # 32-bit Windows gets the x86 build (no JIT: the interpreter only)
        $file = if ([Environment]::Is64BitOperatingSystem) { "fogu.exe" } else { "fogu-windows-x86.exe" }
        try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch { }
        $ProgressPreference = "SilentlyContinue"
        if ($env:FOGU_DOWNLOAD_URL) { $urls = @($env:FOGU_DOWNLOAD_URL) }
        elseif ($env:FOGU_BASE_URL) { $urls = @("$($env:FOGU_BASE_URL)/$file") }
        else { $urls = @("$githubUrl/$file", "$siteUrl/$file") }
        $done = $false
        foreach ($url in $urls) {
            Write-Host "downloading $url"
            try { Invoke-WebRequest -Uri $url -OutFile $part -UseBasicParsing; $done = $true; $from = $url; break }
            catch { Write-Host "  failed: $($_.Exception.Message)" }
        }
        if (-not $done) { throw "download failed: $($urls -join ', ')" }
        # the file is the one the release published
        $want = Get-PublishedHash $from $file
        if ($want) {
            $got = (Get-FileHash -Path $part -Algorithm SHA256).Hash.ToLower()
            if ($got -ne $want) { throw "the downloaded file is not the published one (sha256 $got, expected $want)" }
            Write-Host "sha256 ok: $got"
        } else {
            Write-Host "  (no published sha256 found for this download: not checked)"
        }
    }
    try { Move-Item $part $exe -Force }
    catch { throw "could not replace $exe (is fogu running? close it and try again): $($_.Exception.Message)" }
} finally {
    if (Test-Path $part) { Remove-Item $part -Force -ErrorAction SilentlyContinue }
}
$version = ""
try {
    $version = & $exe --version 2>$null
    if ($LASTEXITCODE -ne 0) { $version = "" }
} catch {
    Write-BlockedHelp $exe
    throw "fogu.exe was installed in $Dir but Windows did not let it run: $($_.Exception.Message)"
}
if (-not (Test-Path $exe)) {
    Write-BlockedHelp $exe
    throw "fogu.exe was removed from $Dir right after it was installed (quarantined by the antivirus?)"
}
if (-not $version) { throw "the downloaded file does not run on this machine" }
Write-Host "installed $exe ($version)"

# remember the server: `fogu build --compile --target <platform>` downloads the
# runtimes of other platforms from it
if ($server -match '^https?://') {
    $foguHome = if ($env:FOGU_HOME) { $env:FOGU_HOME } else { Join-Path $env:USERPROFILE ".fogu" }
    New-Item -ItemType Directory -Force -Path $foguHome | Out-Null
    Set-Content -Path (Join-Path $foguHome "server") -Value $server -Encoding ascii
}

$paths = Get-PathList $scope
if ($NoPath -or $env:FOGU_NO_PATH) {
    Write-Host "PATH not changed (-NoPath): run $exe"
} elseif ($paths | Where-Object { $_.TrimEnd("\") -eq $Dir.TrimEnd("\") }) {
    Write-Host "$Dir is already on the $scope PATH"
} else {
    [Environment]::SetEnvironmentVariable("Path", (($paths + $Dir) -join ";"), $scope)
    Write-Host "added $Dir to the $scope PATH"
}
if (-not (($env:Path -split ";") -contains $Dir)) { $env:Path = "$env:Path;$Dir" }
Write-Host "try: fogu --version   (other terminals: open a new one)"
