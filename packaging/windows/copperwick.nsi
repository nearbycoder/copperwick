; Copperwick installer (per-user, no administrator rights needed).
; Built by scripts/package-windows.sh: makensis -DVERSION=1.0.0 -DSTAGE=<dir> -DOUTFILE=<exe> copperwick.nsi
Unicode true
!include "MUI2.nsh"

Name "Copperwick"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Copperwick"
InstallDirRegKey HKCU "Software\Copperwick" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Copperwick ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Copperwick"
VIAddVersionKey "FileDescription" "Copperwick installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright 2026 Copperwick"

!define MUI_ICON "${STAGE}\Copperwick.ico"
!define MUI_UNICON "${STAGE}\Copperwick.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Copperwick.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Copperwick"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${STAGE}\EULA.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Copperwick" SecMain
  SetOutPath "$INSTDIR"
  File /r "${STAGE}\*.*"
  WriteRegStr HKCU "Software\Copperwick" "InstallDir" "$INSTDIR"
  ; copperwick:// links (license activation from the browser).
  WriteRegStr HKCU "Software\Classes\copperwick" "" "URL:Copperwick"
  WriteRegStr HKCU "Software\Classes\copperwick" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\copperwick\DefaultIcon" "" "$INSTDIR\Copperwick.exe,0"
  WriteRegStr HKCU "Software\Classes\copperwick\shell\open\command" "" '"$INSTDIR\Copperwick.exe" "%1"'
  CreateShortcut "$SMPROGRAMS\Copperwick.lnk" "$INSTDIR\Copperwick.exe" "" "$INSTDIR\Copperwick.exe" 0
  WriteUninstaller "$INSTDIR\Uninstall Copperwick.exe"
  !define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\Copperwick"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "Copperwick"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Copperwick"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\Copperwick.exe"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall Copperwick.exe"'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ; The ledger, backups and models in %APPDATA%\Copperwick are kept.
  RMDir /r "$INSTDIR"
  Delete "$SMPROGRAMS\Copperwick.lnk"
  DeleteRegKey HKCU "Software\Classes\copperwick"
  DeleteRegKey HKCU "Software\Copperwick"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Copperwick"
SectionEnd
