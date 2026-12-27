<#
Builds the Windows release archives from binaries that are already in target/release:

  dalga-<tag>-windows-x86_64.zip        Dalga, browser extension and all runtime tools (bin/)
  dalga-<tag>-windows-x86_64-lite.zip   the same without the tools
  dalga-<tag>-third-party-sources.zip   source code of the bundled copyleft tools

Tool versions and checksums are pinned in packaging/windows-tools.json; any mismatch stops the build.
#>
param(
    [Parameter(Mandatory)][string]$Tag,
    [string]$OutDir = 'dist',
    [string]$BinDir = 'target/release'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = Split-Path $PSScriptRoot -Parent
$OutDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutDir)
$full = Join-Path $OutDir "dalga-$Tag-windows-x86_64"
$lite = "$full-lite"
$sources = Join-Path $OutDir "dalga-$Tag-third-party-sources"
$work = Join-Path $OutDir 'work'
foreach ($dir in $full, $lite, $sources, $work) {
    if (Test-Path $dir) { throw "$dir already exists; use an empty output folder." }
    New-Item -ItemType Directory -Path $dir | Out-Null
}

function Get-RemoteFile([string]$Url, [string]$Path) {
    Invoke-WebRequest -Uri $Url -OutFile $Path -MaximumRetryCount 4 -RetryIntervalSec 5
}

function Expand-Tool([string]$Archive, [string]$Dest) {
    New-Item -ItemType Directory -Path $Dest | Out-Null
    if (Get-Command 7z -ErrorAction SilentlyContinue) { & 7z x $Archive "-o$Dest" -y | Out-Null }
    else { & "$env:SystemRoot\System32\tar.exe" -xf $Archive -C $Dest }
    if ($LASTEXITCODE -ne 0) { throw "Could not unpack $Archive" }
}

# --- Dalga itself (both archives) ---
New-Item -ItemType Directory -Path "$lite/config" | Out-Null
Copy-Item "$BinDir/dalga.exe", "$BinDir/dalga-cli.exe" $lite
Copy-Item "$repo/config/*.toml" "$lite/config"
Copy-Item "$repo/README.md", "$repo/LICENSE-MIT", "$repo/LICENSE-APACHE", "$repo/assets/fonts/Inter-LICENSE.txt" $lite
Copy-Item "$repo/extension" "$lite/extension" -Recurse
Copy-Item "$lite/*" $full -Recurse

# --- Pinned runtime tools ---
$tools = (Get-Content "$repo/packaging/windows-tools.json" -Raw | ConvertFrom-Json).tools
$notice = @(
    'Dalga starts the programs in bin/ as separate processes. They are unmodified builds by their'
    'own projects, each under its own licence (texts in licenses/). The source code of the GPL'
    "programs is in dalga-$Tag-third-party-sources.zip on the same release page:"
    "https://github.com/waldseelen/dalga/releases/tag/$Tag"
    ''
)
$n = 0
foreach ($tool in $tools) {
    $stamp = [datetime]::ParseExact($tool.date, 'yyyy-MM-dd', [cultureinfo]::InvariantCulture)
    foreach ($dl in $tool.downloads) {
        $n++
        $file = Join-Path $work ("$n-" + ($dl.url -split '/')[-1])
        Get-RemoteFile $dl.url $file
        $hash = (Get-FileHash $file -Algorithm SHA256).Hash
        if ($hash -ne $dl.sha256) { throw "Checksum mismatch for $($dl.url): expected $($dl.sha256), got $hash" }
        $unpacked = $null
        foreach ($take in $dl.take.PSObject.Properties) {
            # "." means the download is the file itself, not an archive.
            $from = $file
            if ($take.Name -ne '.') {
                if (-not $unpacked) { $unpacked = Join-Path $work "x$n"; Expand-Tool $file $unpacked }
                $from = Join-Path $unpacked $take.Name
            }
            $to = Join-Path $full $take.Value
            New-Item -ItemType Directory -Force -Path (Split-Path $to) | Out-Null
            Copy-Item $from $to
            # Dalga runs the newer of this copy and an in-app update: date it by its own release.
            (Get-Item $to).LastWriteTime = $stamp
        }
    }
    foreach ($src in $tool.sources) { Get-RemoteFile $src.url (Join-Path $sources $src.file) }
    $notice += "$($tool.name) $($tool.version)", "  Licence: $($tool.license)", "  Project: $($tool.home)", "  Build:   $($tool.downloads[0].url)"
    $notice += $tool.sources | ForEach-Object { "  Source:  $($_.url)" }
    $notice += ''
}
Set-Content "$full/THIRD-PARTY.txt" $notice
Copy-Item "$full/THIRD-PARTY.txt" $sources

# --- Every tool must start before it is shipped ---
foreach ($exe in 'mpv', 'yt-dlp', 'deno', 'aria2c', 'ffmpeg', 'ffprobe') {
    $flag = if ($exe -like 'ff*') { '-version' } else { '--version' }
    $line = & "$full/bin/$exe.exe" $flag | Select-Object -First 1
    if ($LASTEXITCODE -ne 0) { throw "$exe does not start" }
    Write-Output "$exe`: $line"
}

foreach ($dir in $full, $lite, $sources) {
    Compress-Archive -Path "$dir/*" -DestinationPath "$dir.zip"
    Write-Output ('{0}: {1:N0} MB' -f (Split-Path "$dir.zip" -Leaf), ((Get-Item "$dir.zip").Length / 1MB))
}
