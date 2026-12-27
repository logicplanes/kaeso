; Windows lets nobody write over the file of a program that still runs, but lets it be renamed. The app ends its kaeso
; command when it is closed, yet that can take a moment longer than the installer waits.
!macro NSIS_HOOK_PREINSTALL
  Delete "$INSTDIR\command\*.tmp"
  Delete "$INSTDIR\command\kaeso.exe"
  ${If} ${FileExists} "$INSTDIR\command\kaeso.exe"
    GetTempFileName $0 "$INSTDIR\command"
    Delete $0
    Rename "$INSTDIR\command\kaeso.exe" $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${ForEach} $0 1 25 + 1
    Delete "$INSTDIR\command\kaeso.exe"
    Delete "$INSTDIR\command\*.tmp"
    ${IfNot} ${FileExists} "$INSTDIR\command\*.*"
      ${Break}
    ${EndIf}
    RMDir "$INSTDIR\command"
    ${IfNot} ${FileExists} "$INSTDIR\command"
      ${Break}
    ${EndIf}
    Sleep 200
  ${Next}
  RMDir "$INSTDIR"
!macroend
