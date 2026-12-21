#!/bin/sh
# Runs inside the build container (see build.ps1 and the release workflow).
#   make-installer.sh FOLDER OUTPUT
# Packs the programs and licences in FOLDER into the installer OUTPUT.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
files=$(cd "$1" && pwd)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
# Extra options, such as other names for a test installer, can be given in NSIS_OPTIONS.
makensis -V2 -WX -NOCD ${NSIS_OPTIONS:-} \
    "-DVERSION=$version" "-DROOT=$root" "-DFILES=$files" "-DOUT=$2" \
    "$root/tools/installer/openm68.nsi"
