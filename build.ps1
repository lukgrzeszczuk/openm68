# Builds the Windows app in Docker and puts the programs in dist\.
# -Test also runs the unit tests (they use a simulated mouse, not real hardware).
param([switch]$Test)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
docker build -q -t m68-build "$root\docker"
if ($LASTEXITCODE) { throw 'Could not create the build image.' }
$run = @('run', '--rm', '-v', "${root}:/src", '-v', 'm68-cargo:/usr/local/cargo/registry', '-v', 'm68-target:/target', 'm68-build')
if ($Test) {
    docker @run cargo test --lib
    if ($LASTEXITCODE) { throw 'Tests failed.' }
}
docker @run cargo build --release --target x86_64-pc-windows-gnu
if ($LASTEXITCODE) { throw 'Build failed.' }
docker @run sh -c 'mkdir -p dist && cp /target/x86_64-pc-windows-gnu/release/openm68.exe /target/x86_64-pc-windows-gnu/release/m68ctl.exe /target/x86_64-pc-windows-gnu/release/m68rate.exe dist/'
if ($LASTEXITCODE) { throw 'Could not copy the programs. Is the app still running?' }
Get-ChildItem "$root\dist\*.exe" | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 2) } }
