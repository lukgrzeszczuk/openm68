; The OpenM68 installer and uninstaller, built with NSIS by make-installer.sh.
; docs/installer.md describes what it does and what must stay the same between versions.
; Installs for the current user only, so it needs no administrator rights and the app
; can still update itself.

Unicode true
!ifndef VERSION | FILES | OUT
  !error "Use make-installer.sh"
!endif

; Names shared with the app (src/main.rs, src/tray.rs, src/system.rs). Test installers use others.
!ifndef NAME
  !define NAME "OpenM68"
  !define TRAY_LOCK "openm68-tray"
  !define TRAY_CLASS "OpenM68Tray"
  !define WINDOW_LOCK "openm68-window"
  !define DATA "$APPDATA\openm68"
!endif
!define WINDOW_CLASS "Window Class"
!define WINDOW_TITLE "OpenM68"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define SITE "https://github.com/lukgrzeszczuk/openm68"

; Exit codes for silent use: 1 cancelled, 2 failed, 3 unsupported Windows, 4 could not close the app.
!define FAILED 2
!define UNSUPPORTED 3
!define STILL_OPEN 4

!include MUI2.nsh
!include LogicLib.nsh
!include x64.nsh
!include WinVer.nsh
!include FileFunc.nsh
!include WordFunc.nsh

Name "${NAME}"
OutFile "${OUT}"
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
AllowSkipFiles off
BrandingText "OpenM68 ${VERSION}, not made or supported by Cherry"
VIProductVersion "${VERSION}.0"
VIFileVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "OpenM68"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "OpenM68 (unofficial) setup"
VIAddVersionKey "LegalCopyright" "MIT licence"

Var WasRunning

!define MUI_ICON "${ROOT}/assets/icon.ico"
!define MUI_UNICON "${ROOT}/assets/icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${ROOT}/assets/installer.bmp"
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TITLE "Install OpenM68 ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "OpenM68 is an unofficial settings app for the Cherry Xtrfy M68 Pro mouse.$\r$\n$\r$\nIt will be installed for your Windows account, with a shortcut in the Start menu, in:$\r$\n$INSTDIR$\r$\n$\r$\nIf OpenM68 is open, it will be closed first. Your settings are kept. If it already starts with Windows, the installed copy will start instead."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "OpenM68 is installed"
!define MUI_FINISHPAGE_TEXT "You can open it from the Start menu. To remove it, use Installed apps in Windows Settings."
!define MUI_FINISHPAGE_RUN "$INSTDIR\openm68.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open OpenM68"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Puts 1 in RESULT while a program holds the name, which it does until it has fully ended.
!macro Holds LOCK RESULT
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "${LOCK}") p .r9'
  ${If} $9 P<> 0
    System::Call 'kernel32::CloseHandle(p r9)'
    StrCpy ${RESULT} 1
  ${EndIf}
!macroend

; Asks a window to close the way its close button does, so the app can finish saving.
!macro CloseWindow CLASS TITLE
  System::Call 'user32::FindWindowW(w "${CLASS}", ${TITLE}) p .r9'
  ${If} $9 P<> 0
    System::Call 'user32::PostMessageW(p r9, i 0x10, p 0, p 0)'
  ${EndIf}
!macroend

; Closes the app wherever it runs from, and waits until it has ended.
!macro CloseAppFunction UN
Function ${UN}CloseApp
  again:
  StrCpy $1 0
  ${Do}
    StrCpy $2 0
    !insertmacro Holds "${TRAY_LOCK}" $2
    ${If} $2 = 1
      StrCpy $WasRunning 1
    ${EndIf}
    !insertmacro Holds "${WINDOW_LOCK}" $2
    ${If} $2 = 0
      Return
    ${EndIf}
    IntOp $3 $1 % 10
    ${If} $3 = 0
      !insertmacro CloseWindow "${WINDOW_CLASS}" 'w "${WINDOW_TITLE}"'
      !insertmacro CloseWindow "${TRAY_CLASS}" 'p 0'
    ${EndIf}
    Sleep 100
    IntOp $1 $1 + 1
  ${LoopUntil} $1 >= 150
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "OpenM68 is still running. Right-click its icon near the clock, choose Exit, and then try again." /SD IDCANCEL IDRETRY again
  SetErrorLevel ${STILL_OPEN}
  Quit
FunctionEnd

; Makes sure that a program can be replaced or removed before anything is changed.
Function ${UN}CheckFree
  Exch $0
  again:
  ${If} ${FileExists} "$INSTDIR\$0"
    ClearErrors
    FileOpen $1 "$INSTDIR\$0" a
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$0 is in use. Close it, and then try again." /SD IDCANCEL IDRETRY again
      SetErrorLevel ${STILL_OPEN}
      Quit
    ${EndIf}
    FileClose $1
  ${EndIf}
  Pop $0
FunctionEnd
!macroend
!insertmacro CloseAppFunction ""
!insertmacro CloseAppFunction "un."

!macro PrepareFiles UN
  StrCpy $WasRunning 0
  DetailPrint "Closing OpenM68 if it is open..."
  Call ${UN}CloseApp
  Push "openm68.exe"
  Call ${UN}CheckFree
  Push "m68ctl.exe"
  Call ${UN}CheckFree
  Push "m68rate.exe"
  Call ${UN}CheckFree
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "OpenM68 needs 64-bit Windows 10 or 11." /SD IDOK
    SetErrorLevel ${UNSUPPORTED}
    Quit
  ${EndIf}
  ; Read from the program itself, because the app may have updated itself.
  ClearErrors
  GetDLLVersion "$INSTDIR\openm68.exe" $0 $1
  ${IfNot} ${Errors}
    IntOp $2 $0 >> 16
    IntOp $2 $2 & 0xFFFF
    IntOp $3 $0 & 0xFFFF
    IntOp $4 $1 >> 16
    IntOp $4 $4 & 0xFFFF
    ${VersionCompare} "$2.$3.$4" "${VERSION}" $5
    ${If} $5 = 1
      MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "A newer version, OpenM68 $2.$3.$4, is already installed. Replace it with ${VERSION}?" /SD IDYES IDYES older
      SetErrorLevel 1
      Quit
      older:
    ${EndIf}
  ${EndIf}
FunctionEnd

Section
  !insertmacro PrepareFiles ""
  SetOutPath "$INSTDIR"
  ClearErrors
  File "${FILES}/m68ctl.exe"
  File "${FILES}/m68rate.exe"
  File "${FILES}/LICENSE"
  File "${FILES}/THIRD-PARTY-LICENSES.txt"
  File "${FILES}/openm68.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "OpenM68 could not be installed in $INSTDIR." /SD IDOK
    SetErrorLevel ${FAILED}
    Quit
  ${EndIf}

  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\openm68.exe" "" "" "" "" "" "Settings for the Cherry Xtrfy M68 Pro mouse (unofficial)"

  ; The app keeps DisplayVersion right when it updates itself (record_version in src/system.rs).
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\openm68.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "lukgrzeszczuk"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${SITE}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0

  ; "Start with Windows" is never turned on here, but if it is on, it must start this copy.
  ReadRegStr $0 HKCU "${RUN_KEY}" "${NAME}"
  ${If} $0 != ""
    WriteRegStr HKCU "${RUN_KEY}" "${NAME}" '"$INSTDIR\openm68.exe" --tray'
  ${EndIf}

  ; Buttons that were remapped before keep working.
  ${If} $WasRunning = 1
    Exec '"$INSTDIR\openm68.exe" --tray'
  ${EndIf}
SectionEnd

Section "Uninstall"
  !insertmacro PrepareFiles "un."
  ; Only what the installer and the app put there; anything else in the folder stays.
  Delete "$INSTDIR\openm68.exe"
  Delete "$INSTDIR\m68ctl.exe"
  Delete "$INSTDIR\m68rate.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\.openm68-update"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"

  ReadRegStr $0 HKCU "${RUN_KEY}" "${NAME}"
  ${If} $0 == '"$INSTDIR\openm68.exe" --tray'
    DeleteRegValue HKCU "${RUN_KEY}" "${NAME}"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ${If} ${FileExists} "${DATA}\*.*"
    MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "Also delete your OpenM68 data? It holds your button choices, macros and the backup of the mouse's original settings.$\r$\n$\r$\nKeep the data if you may use OpenM68 again." /SD IDNO IDNO keep
    RMDir /r "${DATA}"
    keep:
  ${EndIf}
SectionEnd
