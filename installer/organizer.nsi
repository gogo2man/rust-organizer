; 個人管理（Rust 手帳）安裝程式 — 用 NSIS 3 編譯：
;   makensis installer/organizer.nsi
; 需要先編譯好 target/x86_64-pc-windows-gnu/release/{organizer,or3export}.exe
Unicode true
!include "MUI2.nsh"

!define APPNAME "個人管理"
!define APPID "RustOrganizer"
!ifndef VERSION
  !define VERSION "0.6.0"
!endif
!define BIN "..\target\x86_64-pc-windows-gnu\release"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPID}"

Name "${APPNAME}"
OutFile "..\target\RustOrganizer-Setup-${VERSION}.exe"
; 安裝到使用者自己的資料夾，不需要系統管理員權限；資料檔放在程式旁邊。
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${APPID}"
InstallDirRegKey HKCU "Software\${APPID}" "InstallDir"
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1028 "ProductName" "${APPNAME}"
VIAddVersionKey /LANG=1028 "FileDescription" "${APPNAME} 安裝程式"
VIAddVersionKey /LANG=1028 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1028 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1028 "LegalCopyright" "MIT License"

!define MUI_ICON "..\organizer\assets\organizer.ico"
!define MUI_UNICON "..\organizer\assets\organizer.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\organizer.exe"
!define MUI_FINISHPAGE_RUN_TEXT "啟動「${APPNAME}」"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "TradChinese"

Section "!${APPNAME}（必要）" SecMain
  SectionIn RO
  ; 程式可能縮在系統匣裡執行中，先請它正常關閉，才能覆蓋 organizer.exe。
  nsExec::Exec 'taskkill /IM organizer.exe'
  Sleep 1500
  SetOutPath "$INSTDIR"
  File "${BIN}\organizer.exe"
  File "${BIN}\or3export.exe"
  File "..\organizer\assets\organizer.ico"
  File /oname=README.txt "..\README.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APPNAME}"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk" "$INSTDIR\organizer.exe" "" "$INSTDIR\organizer.ico"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\解除安裝.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\${APPID}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "gogo2man"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\organizer.ico"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "開機時自動執行（縮到系統匣，才能準時提醒）" SecAutostart
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APPID}" '"$INSTDIR\organizer.exe" --minimized'
SectionEnd

Section "桌面捷徑" SecDesktop
  CreateShortCut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\organizer.exe" "" "$INSTDIR\organizer.ico"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "手帳程式 organizer.exe 與 .OR3 匯出工具 or3export.exe。"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} "登入 Windows 時自動啟動個人管理（縮到右下角系統匣），重要事項的提醒才會準時跳出。之後可在「檔案 → 設定」關閉。"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "在桌面建立「${APPNAME}」捷徑。"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; 解除安裝只移除程式檔，保留使用者資料（organizer-data.json、附件）。
Section "Uninstall"
  nsExec::Exec 'taskkill /IM organizer.exe'
  Sleep 1500
  Delete "$INSTDIR\organizer.exe"
  Delete "$INSTDIR\or3export.exe"
  Delete "$INSTDIR\organizer.ico"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk"
  Delete "$SMPROGRAMS\${APPNAME}\解除安裝.lnk"
  RMDir "$SMPROGRAMS\${APPNAME}"
  Delete "$DESKTOP\${APPNAME}.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APPID}"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\${APPID}"
SectionEnd
