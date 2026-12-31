; AxisSim installer for one user. The program keeps axissim.json beside itself,
; so it must live in a folder that the user may write to.
Unicode true
!include "MUI2.nsh"
!ifndef VERSION
  !error "makensis -DVERSION=x.y.z"
!endif
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AxisSim"

Name "AxisSim ${VERSION}"
OutFile "..\dist\AxisSim-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\AxisSim"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "AxisSim"
VIAddVersionKey "FileDescription" "AxisSim Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" ""

!define MUI_ICON "axissim.ico"
!define MUI_UNICON "axissim.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\axissim.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Mở AxisSim"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Vietnamese"

; Windows refuses to open a running program for writing.
!macro WAIT_CLOSED
  IfFileExists "$INSTDIR\axissim.exe" 0 closed
  retry:
    ClearErrors
    FileOpen $0 "$INSTDIR\axissim.exe" a
    IfErrors 0 free
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "AxisSim đang chạy. Hãy đóng AxisSim rồi bấm Retry." /SD IDCANCEL IDRETRY retry
    SetErrorLevel 2
    Quit
  free:
    FileClose $0
  closed:
!macroend

Section "AxisSim" MAIN
  SectionIn RO
  !insertmacro WAIT_CLOSED
  SetOutPath "$INSTDIR"
  File "..\target\x86_64-pc-windows-gnu\release\axissim.exe"
  File "axissim.ico"
  File "..\dist\AxisSim.xml"
  File "..\README.md"
  File "/oname=NotoSans-OFL.txt" "..\assets\OFL.txt"
  SetOutPath "$INSTDIR\docs"
  File "..\docs\palletizer.png"
  File "..\docs\pick-and-place.png"
  SetOutPath "$INSTDIR\codesys"
  File "..\codesys\*.st"
  SetOutPath "$INSTDIR\codesys\tao-project"
  File "..\codesys\tao-project\*.py"
  SetOutPath "$INSTDIR"
  CreateShortcut "$SMPROGRAMS\AxisSim.lnk" "$INSTDIR\axissim.exe" "" "$INSTDIR\axissim.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "AxisSim"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\axissim.ico"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1

  IfFileExists "$WINDIR\System32\Npcap\wpcap.dll" npcap
  IfFileExists "$WINDIR\Sysnative\Npcap\wpcap.dll" npcap
    MessageBox MB_YESNO|MB_ICONINFORMATION "Máy chưa có Npcap. AxisSim vẫn chạy được, nhưng cần Npcap để nối với CODESYS. Mở trang tải Npcap?" /SD IDNO IDNO npcap
    ExecShell "open" "https://npcap.com/#download"
  npcap:
SectionEnd

Section "Biểu tượng trên màn hình nền"
  CreateShortcut "$DESKTOP\AxisSim.lnk" "$INSTDIR\axissim.exe" "" "$INSTDIR\axissim.ico"
SectionEnd

Section "Uninstall"
  !insertmacro WAIT_CLOSED
  Delete "$INSTDIR\axissim.exe"
  Delete "$INSTDIR\axissim.ico"
  Delete "$INSTDIR\axissim.lock"
  Delete "$INSTDIR\AxisSim.xml"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\NotoSans-OFL.txt"
  Delete "$INSTDIR\docs\palletizer.png"
  Delete "$INSTDIR\docs\pick-and-place.png"
  RMDir "$INSTDIR\docs"
  Delete "$INSTDIR\codesys\tao-project\*.py"
  RMDir "$INSTDIR\codesys\tao-project"
  Delete "$INSTDIR\codesys\*.st"
  RMDir "$INSTDIR\codesys"
  MessageBox MB_YESNO|MB_ICONQUESTION "Xóa cả file cài đặt axissim.json?" /SD IDNO IDNO keep
    Delete "$INSTDIR\axissim.json"
    Delete "$INSTDIR\axissim.json.bak"
  keep:
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\AxisSim.lnk"
  Delete "$DESKTOP\AxisSim.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
