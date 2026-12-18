<#
.SYNOPSIS
  Builds the tracker mod's release zip, vaalforged-tracker-<version>.zip, and its release notes into out/.
.DESCRIPTION
  A LocalExile release (LocalExile.exe) cannot build mods from source: Waypoint installs a mod there only from the zip
  of its release, tag <id>-v<version>. The zip holds what goes into Mods/Binaries/vaalforged-tracker/: the built
  vaalforged-tracker.dll and mod.json, without .pdb files and without the server's own assemblies (GameServer.*), which
  the Gateway brings.
  -Tag (vaalforged-tracker-v<version>) fails when mod.json has another version.
  Run from the repository root:
    .github/scripts/build-release.ps1 -LocalExileRoot ..\LocalExile   (a LocalExile v0.7.3-beta checkout)
#>
param(
    [string]$Tag,
    [Parameter(Mandatory)][string]$LocalExileRoot,
    [string]$OutFolder
)
$ErrorActionPreference = 'Stop'
$Id = 'vaalforged-tracker'
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if (-not $OutFolder) { $OutFolder = Join-Path $root 'out' }
$LocalExileRoot = (Resolve-Path -LiteralPath $LocalExileRoot).Path
New-Item -ItemType Directory -Force -Path $OutFolder | Out-Null
$OutFolder = (Resolve-Path -LiteralPath $OutFolder).Path

$folder = Join-Path $root "mods/$Id"
$manifest = Get-Content -LiteralPath (Join-Path $folder 'mod.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = [string]$manifest.version
if ($version -notmatch '\A\d+\.\d+\.\d+\z') { throw "mods/$Id/mod.json has the version '$version', not <major>.<minor>.<patch>." }
if ($Tag -and $Tag -ne "$Id-v$version") { throw "The tag $Tag does not match mods/$Id/mod.json, which is version ${version}: tag $Id-v$version." }

$name = "$Id-$version"
$build = Join-Path $OutFolder "build/$Id"
$stage = Join-Path $OutFolder $name
foreach ($dir in $build, $stage) { if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force } }
New-Item -ItemType Directory -Path $stage | Out-Null

& dotnet build (Join-Path $folder 'Server') -c Release -nologo -v:minimal "-p:LocalExileRoot=$LocalExileRoot" "-p:ModReleaseOutput=$build/"
if ($LASTEXITCODE -ne 0) { throw "The build of $Id failed." }
if (-not (Test-Path -LiteralPath (Join-Path $build "$Id.dll"))) { throw "The build of $Id made no $Id.dll." }
Get-ChildItem -LiteralPath $build -File |
    Where-Object { $_.Extension -ne '.pdb' -and $_.Name -notlike 'GameServer.*' } |
    Copy-Item -Destination $stage

# Written entry by entry so its paths use '/' on every system.
$zip = Join-Path $OutFolder "$name.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($file in Get-ChildItem -LiteralPath $stage -File | Sort-Object Name) {
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $file.Name, [System.IO.Compression.CompressionLevel]::Optimal)
    }
} finally { $archive.Dispose() }

$describe = (& git -C $LocalExileRoot describe --tags --always).Trim()
$notes = @(
    "The **Vaalforged Tracker mod** $version, for LocalExile $(@($manifest.compatibleClientVersions) -join ', ').",
    '',
    'It writes what happens in your maps for the Vaalforged Tracker program, which is a separate download: the',
    'program''s own releases are the ones tagged `v<version>` (the latest release of this repository).',
    '',
    "Install it with Waypoint's Browse panel (add ``epitqvistor/VAALFORGED-Tracker``), or extract ``$name.zip`` into",
    "``Mods/Binaries/$Id/`` of your LocalExile. Then restart LocalExile.",
    '',
    "Built against LocalExile ``$describe``."
)
[System.IO.File]::WriteAllText((Join-Path $OutFolder "$name.md"), (($notes -join "`n") + "`n"), (New-Object System.Text.UTF8Encoding $false))

Write-Host $zip
Get-ChildItem -LiteralPath $stage -File | ForEach-Object { Write-Host "  $($_.Name)" }
