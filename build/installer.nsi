; TimeStack installer: per user, no administrator rights. Installs to
; %LOCALAPPDATA%\Programs\TimeStack, adds a Start menu shortcut and an entry
; in Installed apps. Uninstalling keeps your data unless you tick the box.
; Built by build/package.sh with makensis.
;
; Feature doc: docs/features/30-packaging-and-updates.md

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

Name "TimeStack"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\TimeStack"
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "TimeStack ${VERSION}"
VIProductVersion "${VERSION_NUM}.0"
VIAddVersionKey "ProductName" "TimeStack"
VIAddVersionKey "FileDescription" "TimeStack installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Apache License 2.0"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\timestack.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start TimeStack"
!insertmacro MUI_PAGE_LICENSE "${LICENSE}"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.DataShow
!insertmacro MUI_UNPAGE_COMPONENTS
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "TimeStack"
  ; A running TimeStack keeps its program file open.
  nsExec::Exec 'taskkill /IM timestack.exe'
  Sleep 800
  SetOutPath "$INSTDIR"
  File "/oname=timestack.exe" "${EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\TimeStack.lnk" "$INSTDIR\timestack.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "DisplayName" "TimeStack"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "Publisher" "apixelsnet"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "DisplayIcon" "$INSTDIR\timestack.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "URLInfoAbout" "https://github.com/apixelsnet/timestack"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack" "NoRepair" 1
SectionEnd

Section "un.TimeStack" SecProgram
  SectionIn RO
  nsExec::Exec 'taskkill /IM timestack.exe'
  Sleep 800
  Delete "$INSTDIR\timestack.exe"
  Delete "$INSTDIR\timestack.previous.exe"
  Delete "$INSTDIR\timestack.new.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\TimeStack.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "TimeStack"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\net.apixels.timestack"
  DeleteRegKey HKCU "Software\Classes\timestack"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\TimeStack"
SectionEnd

Section /o "un.Also delete my TimeStack data (events, settings, mail kept on this PC)" SecData
  RMDir /r "$LOCALAPPDATA\TimeStack"
  RMDir /r "$LOCALAPPDATA\TimeStack.previous"
  RMDir /r "$LOCALAPPDATA\TimeStack.previous-2"
  RMDir /r "$LOCALAPPDATA\TimeStack.previous-3"
  RMDir /r "$LOCALAPPDATA\TimeStack.incoming"
  RMDir /r "$LOCALAPPDATA\TimeStack.outgoing"
  Delete "$LOCALAPPDATA\TimeStack.lock"
  RMDir /r "$LOCALAPPDATA\TimeStack Preview"
  RMDir /r "$LOCALAPPDATA\TimeStack Preview.previous"
  RMDir /r "$LOCALAPPDATA\TimeStack Preview.previous-2"
  RMDir /r "$LOCALAPPDATA\TimeStack Preview.previous-3"
  RMDir /r "$LOCALAPPDATA\TimeStack Preview.incoming"
  RMDir /r "$LOCALAPPDATA\TimeStack Preview.outgoing"
  Delete "$LOCALAPPDATA\TimeStack Preview.lock"
  RMDir /r "$LOCALAPPDATA\net.apixels.timestack"
SectionEnd

Function un.DataShow
FunctionEnd
