; Let other devices of the home or office network in. Public networks such as cafes stay closed.
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Filezy"'
  Pop $0
  nsExec::Exec 'netsh advfirewall firewall add rule name="Filezy" dir=in action=allow program="$INSTDIR\Filezy.exe" profile=private,domain enable=yes'
  Pop $0
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Filezy"'
  Pop $0
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "Filezy"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Filezy"
!macroend
