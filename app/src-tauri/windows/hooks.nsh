; Ganchos del instalador de Windows (NSIS).
;
; Al instalar, el administrador aprueba UNA vez. El instalador registra la tarea
; programada "Vernadisk" con privilegios elevados; la app se relanza por ella
; y ya no muestra el aviso de UAC cada vez que se abre.
; Al desinstalar, la tarea se borra.

!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog 'powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$a = New-ScheduledTaskAction -Execute $\'$INSTDIR\${MAINBINARYNAME}.exe$\' -Argument $\'--elevated$\'; $$p = New-ScheduledTaskPrincipal -UserId ($$env:USERDOMAIN + $\'\$\' + $$env:USERNAME) -LogonType Interactive -RunLevel Highest; $$s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0 -MultipleInstances IgnoreNew; Register-ScheduledTask -TaskName $\'Vernadisk$\' -Action $$a -Principal $$p -Settings $$s -Description $\'Abre Vernadisk con permisos para limpiar archivos de Windows sin preguntar cada vez.$\' -Force | Out-Null"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::ExecToLog 'schtasks /Delete /TN "Vernadisk" /F'
!macroend
