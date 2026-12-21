# Creates the private key that signs OpenM68 releases, outside the repository, and prints the
# public key for PUBLIC_KEY in src\update.rs. Only needed once: see docs\updates.md before
# making another key, because installed copies accept only the key they were built with.
param([string]$KeyFolder = "$env:USERPROFILE\.openm68-signing")
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
New-Item -ItemType Directory -Force $KeyFolder | Out-Null
docker build -q -t m68-build "$root\docker" | Out-Null
if ($LASTEXITCODE) { throw 'Could not create the build image.' }
$run = @('run', '--rm', '-v', "${root}:/src", '-v', 'm68-cargo:/usr/local/cargo/registry', '-v', 'm68-target:/target')
docker @run m68-build cargo build --quiet --locked --bin m68sign --no-default-features --features sign
if ($LASTEXITCODE) { throw 'Could not build m68sign.' }
$public = docker @run --network none -v "${KeyFolder}:/keys" m68-build /target/debug/m68sign new-key /keys/update-key.txt
if ($LASTEXITCODE) { throw 'No key was created.' }
"Private key: $KeyFolder\update-key.txt (back it up, and never commit or share it)"
"Public key:  $public"
