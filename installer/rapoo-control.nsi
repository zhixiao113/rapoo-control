Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "WordFunc.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!define APP_NAME "Rapoo Control"
Name "${APP_NAME}"
OutFile "${OUTPUT}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "${ICON}"
UninstallIcon "${ICON}"
VIProductVersion "${VERSION}.0"
!ifdef TEST_MODE
  VIAddVersionKey "ProductName" "Rapoo Control Installer Fixture"
!else
  VIAddVersionKey "ProductName" "Rapoo Control Installer"
!endif
VIAddVersionKey "FileDescription" "Rapoo Control Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" ""
ShowInstDetails show
ShowUninstDetails show
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\RapooControl.exe"
!define MUI_FINISHPAGE_RUN_TEXT "打开 Rapoo Control"
!define MUI_WELCOMEPAGE_TEXT "将 Rapoo Control 安装到当前用户的固定目录。$\r$\n$\r$\n桌面、开始菜单、开机启动和在线更新将使用同一个入口。$\r$\n$\r$\n配置、快捷键和指针皮肤保留；卸载时同样保留。首次安装 WebView2 Runtime 可能需要联网。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"
!ifdef TEST_MODE
  !define APP_KEY "Software\RapooControl-InstallFixture"
  !define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RapooControl-InstallFixture"
!else
  !define APP_KEY "Software\RapooControl"
  !define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RapooControl"
!endif
!ifndef TEST_MODE
  Var PreviousRun
!endif
Var PreviousVersion
Var SetupMutex
!macro SetupMutexFunction PREFIX
Function ${PREFIX}AcquireSetupMutex
  !ifdef TEST_MODE
    System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\RapooControl.Setup.Fixture") p .r0 ?e'
  !else
    System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\RapooControl.Setup") p .r0 ?e'
  !endif
  Pop $1
  StrCpy $SetupMutex $0
  ${If} $0 = 0
  ${OrIf} $1 = 183
    MessageBox MB_ICONINFORMATION|MB_OK "另一个安装或卸载程序正在运行。" /SD IDOK
    Abort
  ${EndIf}
FunctionEnd
!macroend
!insertmacro SetupMutexFunction ""
!insertmacro SetupMutexFunction "un."
Function .onInit
  SetShellVarContext current
  SetRegView 64
  Call AcquireSetupMutex
  !ifndef TEST_MODE
    ${IfNot} ${RunningX64}
      MessageBox MB_ICONSTOP|MB_OK "此安装包需要 64 位 Windows。" /SD IDOK
      Abort
    ${EndIf}
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Rapoo Control"
  !endif
FunctionEnd

Section "Install"
  SetShellVarContext current
  SetRegView 64
  !ifndef TEST_MODE
    ; Extract only into NSIS' private temporary directory before touching the
    ; installation. These dispatch modes never open UI, settings or HID.
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File /oname=RapooControl.exe "${PAYLOAD}"
    ExecWait '"$PLUGINSDIR\RapooControl.exe" --check-webview' $0
    ${If} $0 != 0
      DetailPrint "正在安装 Microsoft Edge WebView2 Runtime…"
      File /oname=MicrosoftEdgeWebview2Setup.exe "${WEBVIEW}"
      ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" /silent /install' $0
      ExecWait '"$PLUGINSDIR\RapooControl.exe" --check-webview' $0
      ${If} $0 != 0
        MessageBox MB_ICONSTOP|MB_OK "WebView2 Runtime 安装未完成。请联网重试，或从 Microsoft 官网安装后重新运行安装器。" /SD IDOK
        SetErrorLevel 2
        Abort
      ${EndIf}
    ${EndIf}
  !endif
    ; Version resource comparison prevents replacing a newer installed client.
    ${If} ${FileExists} "$INSTDIR\RapooControl.exe"
      GetDLLVersion "$INSTDIR\RapooControl.exe" $0 $1
      IntOp $2 $0 >> 16
      IntOp $3 $0 & 0xffff
      IntOp $4 $1 >> 16
      StrCpy $PreviousVersion "$2.$3.$4"
      ${VersionCompare} "$PreviousVersion" "${VERSION}" $0
      ${If} $0 = 1
        MessageBox MB_ICONSTOP|MB_OK "已安装更新版本，请使用较新安装包。" /SD IDOK
        SetErrorLevel 3
        Abort
      ${EndIf}
    ${EndIf}
  !ifndef TEST_MODE
    retry_close:
      ExecWait '"$PLUGINSDIR\RapooControl.exe" --prepare-installation' $0
      ${If} $0 != 0
        IfSilent close_failed
        MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "客户端暂未退出。请等待设置操作完成；旧版如不支持自动退出，可先在线升级或从托盘退出后重试。" IDRETRY retry_close
        close_failed:
        SetErrorLevel 4
        Abort
      ${EndIf}
    ReadRegStr $PreviousRun HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RapooControl"
  !endif
  SetOutPath "$INSTDIR"
  ClearErrors
  File /oname=.RapooControl.next.exe "${PAYLOAD}"
  IfErrors copy_failed
  ${If} ${FileExists} "$INSTDIR\RapooControl.exe"
    IfFileExists "$INSTDIR\.RapooControl.previous.exe" copy_failed
    Rename "$INSTDIR\RapooControl.exe" "$INSTDIR\.RapooControl.previous.exe"
    IfErrors copy_failed
  ${EndIf}
  ClearErrors
  Rename "$INSTDIR\.RapooControl.next.exe" "$INSTDIR\RapooControl.exe"
  ${If} ${Errors}
    Rename "$INSTDIR\.RapooControl.previous.exe" "$INSTDIR\RapooControl.exe"
    Goto copy_failed
  ${EndIf}
  Delete "$INSTDIR\.RapooControl.previous.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${APP_KEY}" "InstalledBySetup" "1"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Rapoo Control"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Rapoo Control"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\RapooControl.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  !ifdef TEST_MODE
    CreateShortcut "$INSTDIR\Rapoo Control.lnk" "$INSTDIR\RapooControl.exe"
  !else
    CreateDirectory "$SMPROGRAMS\Rapoo Control"
    CreateShortcut "$SMPROGRAMS\Rapoo Control\Rapoo Control.lnk" "$INSTDIR\RapooControl.exe" "" "$INSTDIR\RapooControl.exe" 0
    CreateShortcut "$DESKTOP\Rapoo Control.lnk" "$INSTDIR\RapooControl.exe" "" "$INSTDIR\RapooControl.exe" 0
    ${If} $PreviousRun != ""
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RapooControl" '"$INSTDIR\RapooControl.exe" --background'
    ${EndIf}
  !endif
  Goto installed
  copy_failed:
    Delete "$INSTDIR\.RapooControl.next.exe"
    MessageBox MB_ICONSTOP|MB_OK "程序文件无法写入，请检查目录权限后重试。" /SD IDOK
    SetErrorLevel 5
    Abort
  installed:
SectionEnd

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  Call un.AcquireSetupMutex
FunctionEnd
Section "Uninstall"
  !ifndef TEST_MODE
    ${If} ${FileExists} "$INSTDIR\RapooControl.exe"
      ExecWait '"$INSTDIR\RapooControl.exe" --prepare-installation' $0
      ${If} $0 != 0
        MessageBox MB_ICONINFORMATION|MB_OK "客户端暂未退出，请等待当前操作完成后再卸载。" /SD IDOK
        SetErrorLevel 4
        Abort
      ${EndIf}
    ${EndIf}
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RapooControl"
    ${If} $0 == '"$INSTDIR\RapooControl.exe" --background'
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RapooControl"
    ${EndIf}
    Delete "$DESKTOP\Rapoo Control.lnk"
    Delete "$SMPROGRAMS\Rapoo Control\Rapoo Control.lnk"
    RMDir "$SMPROGRAMS\Rapoo Control"
  !else
    Delete "$INSTDIR\Rapoo Control.lnk"
  !endif
  ClearErrors
  Delete "$INSTDIR\RapooControl.exe"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP|MB_OK "程序文件仍被占用，请稍后重试卸载。" /SD IDOK
    SetErrorLevel 5
    Abort
  ${EndIf}
  Delete "$INSTDIR\Uninstall.exe"
  ; Non-recursive: retain unknown files and all user configuration/skin data.
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${APP_KEY}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
