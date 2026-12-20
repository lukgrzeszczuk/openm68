#!/bin/sh
# Runs inside the build container (see Make-Notices.ps1 and the release workflow).
# Writes dist/THIRD-PARTY-LICENSES.txt.
set -eu
ABOUT_VERSION=0.9.3
# SHA-256 of the Slint Royalty-free Licence 2.0 text that was read and accepted.
# If Slint changes it, this script stops: read the new terms before updating this.
SLINT_LICENCE=LicenseRef-Slint-Royalty-free-2.0
SLINT_LICENCE_SHA256=5167f5056e850419106ab6265efbdca7cba4d99c849d1445ca0bbf6a1e2315fe

if ! /tools/bin/cargo-about --version 2>/dev/null | grep -q "$ABOUT_VERSION"; then
    cargo install cargo-about --locked --features cli --version "$ABOUT_VERSION" --root /tools
fi
mkdir -p dist
out=dist/THIRD-PARTY-LICENSES.txt
/tools/bin/cargo-about generate \
    --config tools/licences/about.toml \
    --features gui \
    --fail \
    --output-file "$out" \
    tools/licences/about.hbs 2> /tmp/about.log || { cat /tmp/about.log >&2; exit 1; }
grep -v "$SLINT_LICENCE has no license file" /tmp/about.log >&2 || true
# The Slint crates actually built in: cargo-about names each one it has no text for.
slint_crates=$(sed -n "s/.*$SLINT_LICENCE has no license file for crate '\([^']*\)'.*/  \1/p" /tmp/about.log)
test -s "$out" && test -n "$slint_crates"

# cargo-about cannot attach Slint's own licence text, so it is added here, taken
# from the Slint package that is built into the program.
slint_version=$(sed -n '/^name = "slint"$/{n;s/^version = "\(.*\)"$/\1/p}' Cargo.lock)
slint_dir=$(ls -d "${CARGO_HOME:-/usr/local/cargo}"/registry/src/*/"slint-$slint_version" | head -n 1)
licence="$slint_dir/LICENSES/$SLINT_LICENCE.md"
echo "$SLINT_LICENCE_SHA256  $licence" | sha256sum -c --quiet - || {
    echo "The Slint licence text has changed. Read it, then update SLINT_LICENCE_SHA256." >&2
    exit 1
}
{
    echo "================================================================================"
    echo "Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0"
    echo
    echo "Used by:"
    echo "$slint_crates"
    echo "--------------------------------------------------------------------------------"
    echo
    cat "$licence"
    echo
    # The programs are linked with MinGW-w64's startup code. Its licences, as
    # collected by Debian for the package used in the build:
    echo "================================================================================"
    echo "MinGW-w64 runtime (startup code linked into the programs)"
    echo "--------------------------------------------------------------------------------"
    echo
    cat /usr/share/doc/mingw-w64-common/copyright
} >> "$out"
