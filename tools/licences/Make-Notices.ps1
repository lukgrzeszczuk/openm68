# Writes THIRD-PARTY-LICENSES.txt in dist\: the licences of every library built
# into the Windows programs. Runs cargo-about in the build container; the first
# run installs it into a Docker volume, later runs reuse it.
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
docker build -q -t m68-build "$root\docker"
if ($LASTEXITCODE) { throw 'Could not create the build image.' }
docker run --rm -v "${root}:/src" -v 'm68-cargo:/usr/local/cargo/registry' -v 'm68-tools:/tools' m68-build sh /src/tools/licences/make-notices.sh
if ($LASTEXITCODE) { throw 'Could not create the licence notices.' }
Get-Item "$root\dist\THIRD-PARTY-LICENSES.txt" | Select-Object Name, Length
