# Winget

OpenM68 is listed in Microsoft's [winget-pkgs](https://github.com/microsoft/winget-pkgs) since 2027-01-01,
starting with 0.7.0 ([request 513223](https://github.com/microsoft/winget-pkgs/pull/513223), submitted
2026-12-21). People can install it with `winget install lukgrzeszczuk.OpenM68`. Each new version needs its
own request; see [Submitting](#submitting).

## The files

Winget needs three small files for each version. They are made from the published release, so publish it
first:

```powershell
powershell -ExecutionPolicy Bypass -File .\tools\release\New-WingetFiles.ps1 0.7.0
```

The script downloads the public installer for its checksum, writes the files to
`dist\release-0.7.0\winget` in the same folders as in `winget-pkgs`, and runs `winget validate`. It sends
nothing.

- **The name `lukgrzeszczuk.OpenM68` cannot easily be changed** once it is listed.
- **Updates.** The app updates itself and keeps its version in Windows' list right, so Winget sees which
  version is really installed. `winget upgrade` therefore works too, and `RequireExplicitUpgrade`
  is not needed. If Winget's listing is older than the installed version, it offers nothing.
- `ProductCode` is the name of the registry key that the installer writes ([installer.md](installer.md)).

## Testing before submitting

Microsoft's checklist asks for an install from the files. Winget allows this only after an
administrator turns it on, so turn it off again afterwards. In a PowerShell window opened with
**Run as administrator**:

```powershell
winget settings --enable LocalManifestFiles
```

In a normal PowerShell window, in this folder:

```powershell
winget install --manifest .\dist\release-0.7.0\winget\manifests\l\lukgrzeszczuk\OpenM68\0.7.0 --force
```

Then, as administrator again:

```powershell
winget settings --disable LocalManifestFiles
```

Windows shows its SmartScreen warning in this test, because the files are local and the installer is
unsigned: choose **More info**, then **Run anyway**. According to Winget's source code
(`UpdateInstallerFileMotwIfApplicable`), installs from Microsoft's own list are marked as trusted once
the checksum matches, so people who use the listing should not see it.

Tested 2026-12-21 with 0.7.0 on Windows 11, over an installed 0.7.0: Winget reported success and the app
was started again.

## Submitting

1. Fork `microsoft/winget-pkgs` and add the folder `manifests\l\lukgrzeszczuk\OpenM68\VERSION` in a new branch.
   One pull request holds one version of one app.
2. Open a pull request named `New package: lukgrzeszczuk.OpenM68 version 0.7.0`, or for a later version
   `Update: lukgrzeszczuk.OpenM68 to X.Y.Z`, and fill in its checklist truthfully.
3. The first time, a bot asks the maintainer to accept Microsoft's contributor agreement. Only the
   maintainer can do that.
4. Automatic checks install the app and scan it with several antivirus programs, and then a reviewer
   looks at it. If a question is not answered within 10 days, the pull request is closed.
