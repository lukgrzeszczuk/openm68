# Signs a release, so that installed copies of OpenM68 accept it as an update. Run it after
# GitHub has made the draft release and before publishing it. Downloads the zip from the
# draft, signs it with the private key on this PC and adds openm68-update.txt to the draft.
#   .\tools\release\Sign-Update.ps1 0.3.0
# -NoUpload signs a zip that is already in dist\release-VERSION and leaves GitHub alone.
# -PublicKey is only for replacing a leaked key: see "If the key leaks" in docs\updates.md.
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$KeyFolder = "$env:USERPROFILE\.openm68-signing",
    [ValidatePattern('^[0-9a-f]{64}$')][string]$PublicKey,
    [switch]$NoUpload
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$repo = 'lukgrzeszczuk/openm68'
$zip = "openm68-$Version-windows-x64.zip"
$folder = "$root\dist\release-$Version"
if (-not (Test-Path "$KeyFolder\update-key.txt")) { throw "There is no private key in $KeyFolder." }

if (-not $NoUpload) {
    New-Item -ItemType Directory -Force $folder | Out-Null
    gh release download "v$Version" --repo $repo --pattern $zip --dir $folder --clobber
    if ($LASTEXITCODE) { throw "Could not download $zip. Has the Release workflow finished?" }
}

docker build -q -t m68-build "$root\docker" | Out-Null
if ($LASTEXITCODE) { throw 'Could not create the build image.' }
$run = @('run', '--rm', '-v', "${root}:/src", '-v', 'm68-cargo:/usr/local/cargo/registry', '-v', 'm68-target:/target')
docker @run m68-build cargo build --quiet --locked --bin m68sign --no-default-features --features sign
if ($LASTEXITCODE) { throw 'Could not build m68sign.' }
$sign = @('sign', '/keys/update-key.txt', $Version, "dist/release-$Version/$zip", "dist/release-$Version/openm68-update.txt")
if ($PublicKey) { $sign += $PublicKey }
# The key is only readable by this one step, which has no network.
docker @run --network none -v "${KeyFolder}:/keys:ro" m68-build /target/debug/m68sign @sign
if ($LASTEXITCODE) { throw 'The release was not signed.' }

if (-not $NoUpload) {
    gh release upload "v$Version" "$folder\openm68-update.txt" --repo $repo --clobber
    if ($LASTEXITCODE) { throw 'Could not add openm68-update.txt to the release.' }
    "Added openm68-update.txt. Try the programs in $folder\$zip, then publish the draft on GitHub."
}
