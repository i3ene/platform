; Installer for this account, without administrator rights:
; makensis -DVERSION=0.1.0 -DPROGRAM=nabs-launcher.exe -DOUTPUT=setup.exe windows.nsi
Unicode true
!include MUI2.nsh

!define NAME "Not Another Business System"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\org.notbs.Launcher"

Name "${NAME}"
OutFile "${OUTPUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} Launcher"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Apache-2.0"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\nabs-launcher.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "German"

LangString RUNNING ${LANG_ENGLISH} "The launcher is still open. Close it and try again."
LangString RUNNING ${LANG_GERMAN} "Der Launcher ist noch offen. Schließe ihn und versuche es noch einmal."

Section
  SetOutPath "$INSTDIR"
  ClearErrors
  SetOverwrite try
  File "/oname=nabs-launcher.exe" "${PROGRAM}"
  ${If} ${Errors}
    MessageBox MB_ICONEXCLAMATION|MB_OK "$(RUNNING)" /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  SetOverwrite on
  File "/oname=LICENSE.txt" "..\..\..\LICENSE"
  File "..\assets\inter-LICENSE.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\nabs-launcher.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "notbs.org"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\nabs-launcher.exe"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

; Settings, compared certificates and servers stay.
Section "Uninstall"
  Delete "$INSTDIR\nabs-launcher.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\inter-LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
