; Hooks of the Windows installer. The macros come from Tauri's own installer template.

; Stops the background hub, whose running lydrad.exe cannot be replaced or deleted. The app closes first: it would start
; the hub again. `--stop` marks running jobs as interrupted and waits for the end. One that hangs is ended, and Windows
; ends its jobs with it.
!macro LYDRA_STOP_HUB
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  ${If} ${FileExists} "$INSTDIR\lydrad.exe"
    DetailPrint "Stopping the background hub..."
    nsExec::Exec '"$INSTDIR\lydrad.exe" --stop'
    Pop $R0
    ${If} $R0 != 0
      !insertmacro RestartManager_StartSession $R0
      ${If} $R0 != ""
        !insertmacro RestartManager_RegisterFile $R0 "$INSTDIR\lydrad.exe"
        !insertmacro RestartManager_Shutdown $R0
        !insertmacro RestartManager_EndSession $R0
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro LYDRA_STOP_HUB
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro LYDRA_STOP_HUB
!macroend

; An update runs the uninstaller too, and must keep these. Jobs, history and tokens always stay. So does Task Manager's
; "off" (`StartupApproved`): an upgrade by hand also uninstalls first, and must not turn the hub on again. It also gets
; the command back, because its folder stays in the user's Path (`refresh` in src/cli_install.rs).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; The name is `NAME` in src/daemon.rs.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lydra background hub"
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"
    Delete "$PROFILE\.lydra\bin\lydra*.exe"
  ${EndIf}
!macroend
