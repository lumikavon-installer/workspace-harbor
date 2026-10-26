; Uninstall preserves workspace metadata. Only this application's sign-in entry
; is removed; an upgrade reinstates it from persisted settings at next launch.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Workspace Harbor"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "workspace-harbor"
  ${EndIf}
!macroend
