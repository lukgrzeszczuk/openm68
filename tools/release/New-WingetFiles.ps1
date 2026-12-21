# Makes the files that describe a published release for Winget, and checks them with Winget's own
# validator. Sends nothing: docs\winget.md describes how to submit them.
#   .\tools\release\New-WingetFiles.ps1 0.7.0
param([Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$id = 'lukgrzeszczuk.OpenM68'
$schema = '1.28.0'
$site = 'https://github.com/lukgrzeszczuk/openm68'
$url = "$site/releases/download/v$Version/openm68-$Version-setup.exe"

# The checksum comes from the public file, because that is what Winget downloads. A draft is refused.
$setup = Join-Path ([IO.Path]::GetTempPath()) "openm68-$Version-setup-$PID.exe"
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {
    Invoke-WebRequest -UseBasicParsing $url -OutFile $setup
    $hash = (Get-FileHash $setup).Hash
    $stamped = (Get-Item $setup).VersionInfo.FileVersion.Trim()
} finally {
    Remove-Item $setup -ErrorAction SilentlyContinue
}
if ($stamped -ne $Version) { throw "The installer says it is version $stamped." }
$release = Invoke-RestMethod "https://api.github.com/repos/lukgrzeszczuk/openm68/releases/tags/v$Version" -Headers @{ 'User-Agent' = 'OpenM68-release' }
$date = ([datetime]$release.published_at).ToUniversalTime().ToString('yyyy-MM-dd')

$installer = @"
PackageIdentifier: $id
PackageVersion: $Version
MinimumOSVersion: 10.0.0.0
InstallerType: nullsoft
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
UpgradeBehavior: install
ExpectedReturnCodes:
- InstallerReturnCode: 3
  ReturnResponse: systemNotSupported
- InstallerReturnCode: 4
  ReturnResponse: packageInUse
ProductCode: OpenM68
ReleaseDate: $date
Installers:
- Architecture: x64
  InstallerUrl: $url
  InstallerSha256: $hash
ManifestType: installer
ManifestVersion: $schema
"@
$locale = @"
PackageIdentifier: $id
PackageVersion: $Version
PackageLocale: en-US
Publisher: lukgrzeszczuk
PublisherUrl: https://github.com/lukgrzeszczuk
PublisherSupportUrl: $site/issues
PackageName: OpenM68
PackageUrl: $site
License: MIT
LicenseUrl: $site/blob/v$Version/LICENSE
ShortDescription: Unofficial settings app for the Cherry Xtrfy M68 Pro mouse
Description: |-
  OpenM68 is a small, open-source settings app for the Cherry Xtrfy M68 Pro wireless mouse. It is not made, endorsed or supported by Cherry.

  - Change the DPI stages, polling rate, scroll acceleration and MotionSync, which are saved on the mouse (needs the USB cable)
  - Remap the wheel, Back and Forward buttons to keys, shortcuts, media keys or macros, with different choices for each app
  - See the battery level and firmware version
  - Back up the original settings before the first change, and restore them with one click
Moniker: openm68
Tags:
- cherry
- dpi
- m68-pro
- macros
- mouse
- polling-rate
- remap
- xtrfy
ReleaseNotesUrl: $site/releases/tag/v$Version
ManifestType: defaultLocale
ManifestVersion: $schema
"@
$main = @"
PackageIdentifier: $id
PackageVersion: $Version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $schema
"@

# The same folders as in microsoft/winget-pkgs.
$folder = "$root\dist\release-$Version\winget\manifests\l\$($id.Replace('.', '\'))\$Version"
New-Item -ItemType Directory -Force $folder | Out-Null
$files = @(
    @("$id.yaml", 'version', $main),
    @("$id.installer.yaml", 'installer', $installer),
    @("$id.locale.en-US.yaml", 'defaultLocale', $locale)
)
foreach ($file in $files) {
    $name, $type, $text = $file
    $text = "# yaml-language-server: `$schema=https://aka.ms/winget-manifest.$type.$schema.schema.json`n`n$text`n".Replace("`r`n", "`n")
    [IO.File]::WriteAllText("$folder\$name", $text, (New-Object Text.UTF8Encoding $false))
}
winget validate --manifest $folder --disable-interactivity
if ($LASTEXITCODE) { throw 'Winget did not accept the files.' }
"The files are in $folder"
