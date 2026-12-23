; Pemasang Rush Browser untuk Windows (x64 dan arm64).
;
;   makensis /DVERSION=0.1.1 /DARCH=x64 \
;            /DPAYLOAD=<folder berisi rush-browser.exe> \
;            /DOUTFILE=<berkas keluaran> /DICONFILE=<rush.ico> rush.nsi

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel admin
ShowInstDetails show
ShowUninstDetails show

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!ifndef VERSION
  !define VERSION "0.1.1"
!endif
!ifndef ARCH
  !define ARCH "x64"
!endif
!ifndef PAYLOAD
  !error "butuh /DPAYLOAD=<folder yang berisi rush-browser.exe>"
!endif
!ifndef OUTFILE
  !define OUTFILE "rush-setup.exe"
!endif
!ifndef ICONFILE
  !define ICONFILE "rush.ico"
!endif

!define APPNAME "Rush Browser"
!define PUBLISHER "Rush"
!define EXE "rush-browser.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RushBrowser"
!define APPKEY "Software\Rush"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APPNAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\Rush"
InstallDirRegKey HKLM "${APPKEY}" "InstallDir"
BrandingText "${APPNAME} ${VERSION} (${ARCH})"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "${APPNAME}"
VIAddVersionKey /LANG=0 "FileDescription" "Pemasang ${APPNAME}"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "CompanyName" "${PUBLISHER}"
VIAddVersionKey /LANG=0 "LegalCopyright" "${PUBLISHER}"

!define MUI_ICON "${ICONFILE}"
!define MUI_UNICON "${ICONFILE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--open"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

LangString DESC_Core      ${LANG_INDONESIAN} "Mesin Rust dan antarmuka Rush. Wajib dipasang."
LangString DESC_Core      ${LANG_ENGLISH}    "The Rush engine and UI. Required."
LangString DESC_Desktop   ${LANG_INDONESIAN} "Tambahkan ikon Rush Browser di desktop."
LangString DESC_Desktop   ${LANG_ENGLISH}    "Add a Rush Browser icon to the desktop."
LangString DESC_Autostart ${LANG_INDONESIAN} "Jalankan server Rush setiap kali Windows masuk."
LangString DESC_Autostart ${LANG_ENGLISH}    "Start the Rush server every time Windows logs in."
LangString UNINST_DATA    ${LANG_INDONESIAN} "Hapus juga riwayat dan markah di %APPDATA%\Rush?$\r$\n$\r$\nPilih Tidak bila ingin menyimpannya untuk pemasangan berikutnya."
LangString UNINST_DATA    ${LANG_ENGLISH}    "Delete history and bookmarks in %APPDATA%\Rush as well?$\r$\n$\r$\nChoose No to keep them for a later install."

Function .onInit
  SetRegView 64
FunctionEnd

Section "Rush Browser (wajib)" SecCore
  SectionIn RO
  SetShellVarContext all
  SetRegView 64

  ; An upgrade cannot replace an exe that is still running.
  nsExec::ExecToLog 'taskkill /IM "${EXE}" /F'
  Pop $0

  SetOutPath "$INSTDIR"
  File "${PAYLOAD}\${EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Rush"
  CreateShortCut "$SMPROGRAMS\Rush\Rush Browser.lnk" "$INSTDIR\${EXE}" "--open" "$INSTDIR\${EXE}" 0
  CreateShortCut "$SMPROGRAMS\Rush\Uninstall Rush.lnk" "$INSTDIR\uninstall.exe"

  ; Lets `rush-browser` be typed into Win+R and the Run dialog.
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\App Paths\${EXE}" "" "$INSTDIR\${EXE}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\App Paths\${EXE}" "Path" "$INSTDIR"
  WriteRegStr HKLM "${APPKEY}" "InstallDir" "$INSTDIR"

  WriteRegStr HKLM "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKLM "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKLM "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Pintasan desktop" SecDesktop
  SetShellVarContext all
  CreateShortCut "$DESKTOP\Rush Browser.lnk" "$INSTDIR\${EXE}" "--open" "$INSTDIR\${EXE}" 0
SectionEnd

Section /o "Jalankan saat Windows masuk" SecAutostart
  WriteRegStr HKCU "${RUNKEY}" "RushBrowser" '"$INSTDIR\${EXE}"'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} $(DESC_Core)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} $(DESC_Desktop)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} $(DESC_Autostart)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext all
  SetRegView 64

  nsExec::ExecToLog 'taskkill /IM "${EXE}" /F'
  Pop $0

  Delete "$SMPROGRAMS\Rush\Rush Browser.lnk"
  Delete "$SMPROGRAMS\Rush\Uninstall Rush.lnk"
  RMDir "$SMPROGRAMS\Rush"
  Delete "$DESKTOP\Rush Browser.lnk"

  DeleteRegKey HKLM "${UNINSTKEY}"
  DeleteRegKey HKLM "${APPKEY}"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\App Paths\${EXE}"
  DeleteRegValue HKCU "${RUNKEY}" "RushBrowser"

  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  IfSilent keepData
  MessageBox MB_YESNO|MB_ICONQUESTION "$(UNINST_DATA)" IDNO keepData
  RMDir /r "$APPDATA\Rush"
  keepData:
SectionEnd
