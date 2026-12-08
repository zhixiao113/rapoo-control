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
!ifndef TEST_MODE
  !define MUI_FINISHPAGE_RUN "$INSTDIR\RapooControl.exe"
  !define MUI_FINISHPAGE_RUN_TEXT "打开 Rapoo Control"
!endif
!define MUI_WELCOMEPAGE_TEXT "可在下一步选择 Rapoo Control 的安装位置。$\r$\n$\r$\n桌面、开始菜单、开机启动和在线更新将使用所选目录中的同一个入口。$\r$\n$\r$\n配置、快捷键和指针皮肤保留；卸载时同样保留。首次安装 WebView2 Runtime 可能需要联网。"
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ValidateDirectory
!insertmacro MUI_PAGE_DIRECTORY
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
InstallDir "$LOCALAPPDATA\Programs\Rapoo Control"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
!ifndef TEST_MODE
  Var PreviousRun
!endif
Var PreviousVersion
Var SetupMutex
Var PreviousDir
Var TargetCommitted
Var MetadataStarted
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
  ReadRegStr $PreviousDir HKCU "${APP_KEY}" "InstallDir"
  ReadRegStr $0 HKCU "${APP_KEY}" "InstalledBySetup"
  ${If} $0 != "1"
    StrCpy $PreviousDir ""
  ${ElseIfNot} ${FileExists} "$PreviousDir\RapooControl.exe"
    StrCpy $PreviousDir ""
  ${ElseIfNot} ${FileExists} "$PreviousDir\Uninstall.exe"
    StrCpy $PreviousDir ""
  ${EndIf}
  ${If} $INSTDIR == ""
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Rapoo Control"
  ${EndIf}
  !ifndef TEST_MODE
    ${IfNot} ${RunningX64}
      MessageBox MB_ICONSTOP|MB_OK "此安装包需要 64 位 Windows。" /SD IDOK
      Abort
    ${EndIf}
  !endif
FunctionEnd

Function ValidateDirectory
  ; NSIS GetFullPathName can fail for a not-yet-created folder. The Windows
  ; API normalizes absolute paths without requiring the target to exist.
  System::Call 'kernel32::GetFullPathNameW(w "$INSTDIR", i ${NSIS_MAX_STRLEN}, w .r0, p 0) i .r1'
  ${If} $1 == 0
  ${OrIf} $1 >= ${NSIS_MAX_STRLEN}
    SetErrorLevel 6
    Abort
  ${EndIf}
  StrCpy $INSTDIR $0
  StrCpy $0 $INSTDIR 2 1
  ${GetRoot} "$INSTDIR" $1
  ${If} $0 != ":\"
  ${OrIf} $INSTDIR == $1
  ${OrIf} $INSTDIR == "$1\"
    MessageBox MB_ICONSTOP|MB_OK "请选择本机磁盘中的程序文件夹，不能直接安装到磁盘根目录。" /SD IDOK
    SetErrorLevel 6
    Abort
  ${EndIf}
  ${If} $INSTDIR != $PreviousDir
    ${If} ${FileExists} "$INSTDIR\RapooControl.exe"
    ${OrIf} ${FileExists} "$INSTDIR\Uninstall.exe"
      MessageBox MB_ICONSTOP|MB_OK "所选目录已有程序文件，请选择其他文件夹，以免覆盖未登记的程序。" /SD IDOK
      SetErrorLevel 6
      Abort
    ${EndIf}
  ${EndIf}
FunctionEnd

!macro CheckVersion DIRECTORY
  ${If} ${FileExists} "${DIRECTORY}\RapooControl.exe"
    GetDLLVersion "${DIRECTORY}\RapooControl.exe" $0 $1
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
!macroend
!macro BackupKey KEY FILE
  nsExec::ExecToStack '"$SYSDIR\reg.exe" query "HKCU\${KEY}" /reg:64'
  Pop $0
  Pop $1
  ${If} $0 == 0
    nsExec::ExecToStack '"$SYSDIR\reg.exe" export "HKCU\${KEY}" "$PLUGINSDIR\${FILE}.reg" /y /reg:64'
    Pop $0
    Pop $1
    ${If} $0 != 0
      Goto copy_failed
    ${EndIf}
  ${EndIf}
!macroend
!macro RestoreKey KEY FILE
  DeleteRegKey HKCU "${KEY}"
  ${If} ${FileExists} "$PLUGINSDIR\${FILE}.reg"
    nsExec::ExecToStack '"$SYSDIR\reg.exe" import "$PLUGINSDIR\${FILE}.reg" /reg:64'
    Pop $0
    Pop $1
  ${EndIf}
!macroend
!macro BackupShortcut PATH FILE
  ${If} ${FileExists} "${PATH}"
    System::Call 'kernel32::GetFileAttributesW(w "${PATH}") i .r0'
    IntOp $0 $0 & 0x10
    ${If} $0 != 0
      Goto copy_failed
    ${EndIf}
    ClearErrors
    CopyFiles /SILENT "${PATH}" "$PLUGINSDIR\${FILE}.lnk"
    IfErrors copy_failed
  ${EndIf}
!macroend
!macro RestoreShortcut PATH FILE
  ${If} ${FileExists} "$PLUGINSDIR\${FILE}.lnk"
    CopyFiles /SILENT "$PLUGINSDIR\${FILE}.lnk" "${PATH}"
  ${Else}
    Delete "${PATH}"
  ${EndIf}
!macroend
Section "Install"
  SetShellVarContext current
  SetRegView 64
  Call ValidateDirectory
  !insertmacro CheckVersion "$INSTDIR"
  ${If} $PreviousDir != ""
    !insertmacro CheckVersion "$PreviousDir"
  ${EndIf}
  InitPluginsDir
  !ifndef TEST_MODE
    ; Extract only into NSIS' private temporary directory before touching the
    ; installation. These dispatch modes never open UI, settings or HID.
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
  !insertmacro BackupKey "${APP_KEY}" "install-key"
  !insertmacro BackupKey "${UNINSTALL_KEY}" "uninstall-key"
  !ifdef TEST_MODE
    !insertmacro BackupShortcut "$INSTDIR\Rapoo Control.lnk" "fixture-link"
  !else
    !insertmacro BackupShortcut "$DESKTOP\Rapoo Control.lnk" "desktop-link"
    !insertmacro BackupShortcut "$SMPROGRAMS\Rapoo Control\Rapoo Control.lnk" "menu-link"
  !endif
  ${If} ${FileExists} "$INSTDIR\Uninstall.exe"
    ClearErrors
    CopyFiles /SILENT "$INSTDIR\Uninstall.exe" "$PLUGINSDIR\old-uninstall.exe"
    IfErrors copy_failed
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
  ; Retire only the registered installation's two owned executables. Renaming
  ; its old uninstaller prevents it from removing the new entry after a move.
  ${If} $PreviousDir != ""
  ${AndIf} $PreviousDir != $INSTDIR
    IfFileExists "$PreviousDir\.RapooControl.moved.exe" copy_failed
    IfFileExists "$PreviousDir\.RapooControl.moved-uninstall.exe" copy_failed
    Rename "$PreviousDir\RapooControl.exe" "$PreviousDir\.RapooControl.moved.exe"
    IfErrors copy_failed
    Rename "$PreviousDir\Uninstall.exe" "$PreviousDir\.RapooControl.moved-uninstall.exe"
    IfErrors copy_failed
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\RapooControl.exe"
    IfFileExists "$INSTDIR\.RapooControl.previous.exe" copy_failed
    Rename "$INSTDIR\RapooControl.exe" "$INSTDIR\.RapooControl.previous.exe"
    IfErrors copy_failed
  ${EndIf}
  ClearErrors
  Rename "$INSTDIR\.RapooControl.next.exe" "$INSTDIR\RapooControl.exe"
  ${If} ${Errors}
    Goto copy_failed
  ${EndIf}
  StrCpy $TargetCommitted "1"
  ClearErrors
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  IfErrors copy_failed
  StrCpy $MetadataStarted "1"
  ClearErrors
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
  IfErrors copy_failed
  ClearErrors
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
  IfErrors copy_failed
  ; Only retire the old program after installation metadata and entry points
  ; have all been written. Restore these snapshots if any commit step fails.
  Delete "$INSTDIR\.RapooControl.previous.exe"
  ${If} $PreviousDir != ""
  ${AndIf} $PreviousDir != $INSTDIR
    Delete "$PreviousDir\.RapooControl.moved.exe"
    Delete "$PreviousDir\.RapooControl.moved-uninstall.exe"
    !ifdef TEST_MODE
      Delete "$PreviousDir\Rapoo Control.lnk"
    !endif
    ; Never recursively delete: preserve unrelated files in the old directory.
    RMDir "$PreviousDir"
  ${EndIf}
  Goto installed
  copy_failed:
    ${If} $MetadataStarted == "1"
      !insertmacro RestoreKey "${APP_KEY}" "install-key"
      !insertmacro RestoreKey "${UNINSTALL_KEY}" "uninstall-key"
      !ifdef TEST_MODE
        !insertmacro RestoreShortcut "$INSTDIR\Rapoo Control.lnk" "fixture-link"
      !else
        !insertmacro RestoreShortcut "$DESKTOP\Rapoo Control.lnk" "desktop-link"
        !insertmacro RestoreShortcut "$SMPROGRAMS\Rapoo Control\Rapoo Control.lnk" "menu-link"
        ${If} $PreviousRun != ""
          WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "RapooControl" "$PreviousRun"
        ${EndIf}
      !endif
    ${EndIf}
    Delete "$INSTDIR\.RapooControl.next.exe"
    ${If} $TargetCommitted == "1"
      Delete "$INSTDIR\RapooControl.exe"
      ${If} ${FileExists} "$PLUGINSDIR\old-uninstall.exe"
        CopyFiles /SILENT "$PLUGINSDIR\old-uninstall.exe" "$INSTDIR\Uninstall.exe"
      ${Else}
        Delete "$INSTDIR\Uninstall.exe"
      ${EndIf}
    ${EndIf}
    ${If} ${FileExists} "$INSTDIR\.RapooControl.previous.exe"
      Rename "$INSTDIR\.RapooControl.previous.exe" "$INSTDIR\RapooControl.exe"
    ${EndIf}
    ${If} $PreviousDir != ""
    ${AndIf} $PreviousDir != $INSTDIR
      Rename "$PreviousDir\.RapooControl.moved.exe" "$PreviousDir\RapooControl.exe"
      Rename "$PreviousDir\.RapooControl.moved-uninstall.exe" "$PreviousDir\Uninstall.exe"
    ${EndIf}
    MessageBox MB_ICONSTOP|MB_OK "程序文件无法写入，请检查目录权限后重试。" /SD IDOK
    SetErrorLevel 5
    Abort
  installed:
SectionEnd

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  Call un.AcquireSetupMutex
  ReadRegStr $0 HKCU "${APP_KEY}" "InstallDir"
  ${If} $0 != $INSTDIR
    MessageBox MB_ICONINFORMATION|MB_OK "此卸载入口已过期，请从 Windows 已安装的应用中卸载当前版本。" /SD IDOK
    SetErrorLevel 6
    Abort
  ${EndIf}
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
