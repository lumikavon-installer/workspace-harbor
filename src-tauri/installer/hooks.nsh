!include "x64.nsh"

!macro NSIS_HOOK_PREINSTALL
  ${DisableX64FSRedirection}
  IfFileExists "$SYSDIR\vs-workspace-cli.exe" 0 wh_cli_preinstall_done
  IfFileExists "$INSTDIR\vs-workspace-cli.exe" 0 wh_cli_preinstall_conflict
  nsExec::ExecToStack '"$SYSDIR\fc.exe" /b "$SYSDIR\vs-workspace-cli.exe" "$INSTDIR\vs-workspace-cli.exe"'
  Pop $0
  Pop $1
  StrCmp $0 0 wh_cli_preinstall_done
wh_cli_preinstall_conflict:
  ${EnableX64FSRedirection}
  MessageBox MB_OK|MB_ICONSTOP "System32 vs-workspace-cli.exe is not owned by this installation."
  Abort
wh_cli_preinstall_done:
  ${EnableX64FSRedirection}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=vs-workspace-cli.exe "${__FILEDIR__}\..\..\vs-workspace-cli.exe"
  ${DisableX64FSRedirection}
  ClearErrors
  CopyFiles /SILENT "$PLUGINSDIR\vs-workspace-cli.exe" "$INSTDIR\vs-workspace-cli.exe"
  IfErrors wh_cli_install_failed
  CopyFiles /SILENT "$PLUGINSDIR\vs-workspace-cli.exe" "$SYSDIR\vs-workspace-cli.exe"
  IfErrors wh_cli_install_failed wh_cli_install_done
wh_cli_install_failed:
  ${EnableX64FSRedirection}
  MessageBox MB_OK|MB_ICONSTOP "Unable to install vs-workspace-cli.exe to System32."
  Abort
wh_cli_install_done:
  ${EnableX64FSRedirection}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${DisableX64FSRedirection}
  IfFileExists "$INSTDIR\vs-workspace-cli.exe" 0 wh_cli_uninstall_done
  IfFileExists "$SYSDIR\vs-workspace-cli.exe" 0 wh_cli_uninstall_local
  nsExec::ExecToStack '"$SYSDIR\fc.exe" /b "$INSTDIR\vs-workspace-cli.exe" "$SYSDIR\vs-workspace-cli.exe"'
  Pop $0
  Pop $1
  StrCmp $0 0 0 wh_cli_uninstall_local
  Delete "$SYSDIR\vs-workspace-cli.exe"
wh_cli_uninstall_local:
  Delete "$INSTDIR\vs-workspace-cli.exe"
wh_cli_uninstall_done:
  ${EnableX64FSRedirection}
!macroend

; Uninstall preserves workspace metadata. Only this application's sign-in entry
; is removed; an upgrade reinstates it from persisted settings at next launch.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Workspace Harbor"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "workspace-harbor"
  ${EndIf}
!macroend
