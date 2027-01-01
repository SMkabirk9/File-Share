; Let other devices of the home or office network in. Public networks such as cafes stay closed.
!macro FILEZY_PS ARGS
  ; The installer itself is a 32-bit program; the printing commands belong to the 64-bit shell.
  StrCpy $1 "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"
  IfFileExists $1 +2
    StrCpy $1 "powershell.exe"
  nsExec::Exec /TIMEOUT=60000 '"$1" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\printer.ps1" ${ARGS}'
  Pop $0
!macroend
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Filezy"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="Filezy" dir=in action=allow program="$INSTDIR\Filezy.exe" profile=private,domain enable=yes'
  Pop $0
  DetailPrint "Adding the Filezy printer"
  !insertmacro FILEZY_PS ""
!macroend
!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro FILEZY_PS "-Remove"
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Filezy"'
  Pop $0
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "Filezy"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Filezy"
  DeleteRegKey HKCU "Software\Classes\*\shell\Filezy"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\Filezy"
!macroend
