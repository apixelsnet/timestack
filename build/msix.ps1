# Packs timestack.exe into the Microsoft Store package (an unsigned .msix:
# the Store signs it). Needs the Windows SDK (makeappx.exe, makepri.exe),
# which the windows-latest runner has. Run by the Release workflow's Store
# job for each release (not for a pre-release: the Store takes no
# pre-release versions).
#
#   pwsh build/msix.ps1 -Exe <timestack.exe> -Out <folder> `
#     -Name <STORE_IDENTITY_NAME> -Publisher <STORE_PUBLISHER> -PublisherName <STORE_PUBLISHER_NAME>
#
# -Version defaults to the one in Cargo.toml. -LayoutOnly stops after the
# unpacked folder (<Out>\layout), which `Add-AppxPackage -Register
# <Out>\layout\AppxManifest.xml` installs on a PC in Developer Mode, for a test.
#
# Feature doc: docs/features/44-microsoft-store.md
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Out,
    [Parameter(Mandatory)] [string] $Name,
    [Parameter(Mandatory)] [string] $Publisher,
    [Parameter(Mandatory)] [string] $PublisherName,
    [string] $Version,
    [switch] $LayoutOnly
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

if (-not $Version) {
    $Version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
}
if ($Version -match '-') { throw "The Store takes no pre-release versions ($Version)." }
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Not MAJOR.MINOR.PATCH: $Version" }
# Four numbers, the last one 0 (a Store rule).
$packageVersion = "$Version.0"

# The newest Windows SDK's tools.
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$bin = Get-ChildItem $kits -Directory | Where-Object { $_.Name -match '^10\.' -and (Test-Path (Join-Path $_.FullName 'x64\makeappx.exe')) } |
    Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (-not $bin) { throw "makeappx.exe not found under $kits; install the Windows SDK." }
$makeappx = Join-Path $bin.FullName 'x64\makeappx.exe'
$makepri = Join-Path $bin.FullName 'x64\makepri.exe'

function Escape-Xml([string] $s) { [System.Security.SecurityElement]::Escape($s) }

$layout = Join-Path $Out 'layout'
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $layout 'Assets') | Out-Null
Copy-Item $Exe (Join-Path $layout 'timestack.exe')
Copy-Item (Join-Path $root 'build\msix\Assets\*.png') (Join-Path $layout 'Assets')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $layout 'LICENSE.txt')
$manifest = Get-Content -Raw (Join-Path $root 'build\msix\AppxManifest.xml')
$manifest = $manifest.Replace('{{NAME}}', (Escape-Xml $Name)).Replace('{{PUBLISHER}}', (Escape-Xml $Publisher)).
    Replace('{{PUBLISHER_NAME}}', (Escape-Xml $PublisherName)).Replace('{{VERSION}}', $packageVersion)
if ($manifest -match '\{\{[A-Z_]+\}\}') { throw "A value in the manifest was not filled in: $($Matches[0])" }
[System.IO.File]::WriteAllText((Join-Path $layout 'AppxManifest.xml'), $manifest, [System.Text.UTF8Encoding]::new($false))

# The resource index, so Windows picks the logo sizes (targetsize-*) itself.
$config = Join-Path $Out 'priconfig.xml'
& $makepri createconfig /cf $config /dq en-US /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE) { throw "makepri createconfig failed ($LASTEXITCODE)" }
& $makepri new /pr $layout /cf $config /of (Join-Path $layout 'resources.pri') /o | Out-Null
if ($LASTEXITCODE) { throw "makepri new failed ($LASTEXITCODE)" }
Remove-Item $config

if ($LayoutOnly) {
    Write-Host "Layout: $layout ($packageVersion)"
    return
}
$msix = Join-Path $Out "TimeStack-$Version-store.msix"
& $makeappx pack /d $layout /p $msix /o
if ($LASTEXITCODE) { throw "makeappx pack failed ($LASTEXITCODE)" }
Write-Host "Package: $msix ($packageVersion)"
