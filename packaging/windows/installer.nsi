; Plantilla NSIS del instalador de OpenTemplates para Windows.
; packaging/build-windows.ps1 pasa APP_VERSION, APP_ARCH, SOURCE_DIR,
; OUT_FILE e ICON_FILE con /D...

!ifndef APP_VERSION
  !define APP_VERSION "0.0.0"
!endif
!ifndef APP_ARCH
  !define APP_ARCH "x64"
!endif
!ifndef SOURCE_DIR
  !define SOURCE_DIR "target\dist\OpenTemplates_portable"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "target\dist\OpenTemplates_setup.exe"
!endif
!ifndef ICON_FILE
  !define ICON_FILE "packaging\icons\icon.ico"
!endif

Unicode True
Name "OpenTemplates"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\OpenTemplates"
InstallDirRegKey HKCU "Software\OpenTemplates" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "OpenTemplates"
VIAddVersionKey "CompanyName" "Roberto Pombo Otero"
VIAddVersionKey "FileDescription" "OpenTemplates ${APP_VERSION} (${APP_ARCH})"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Roberto Pombo Otero"

!include "MUI2.nsh"

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Spanish"

Section "OpenTemplates" SecMain
  SetOutPath "$INSTDIR"
  File "${SOURCE_DIR}\opentemplates-ui.exe"
  File "${SOURCE_DIR}\LICENSE"
  File "${SOURCE_DIR}\AVISO.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateShortcut "$SMPROGRAMS\OpenTemplates.lnk" "$INSTDIR\opentemplates-ui.exe"
  CreateShortcut "$DESKTOP\OpenTemplates.lnk" "$INSTDIR\opentemplates-ui.exe"

  WriteRegStr HKCU "Software\OpenTemplates" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "DisplayName" "OpenTemplates"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "Publisher" "Roberto Pombo Otero"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "DisplayIcon" "$INSTDIR\opentemplates-ui.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\opentemplates-ui.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\AVISO.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\OpenTemplates.lnk"
  Delete "$DESKTOP\OpenTemplates.lnk"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenTemplates"
  DeleteRegKey HKCU "Software\OpenTemplates"
SectionEnd
