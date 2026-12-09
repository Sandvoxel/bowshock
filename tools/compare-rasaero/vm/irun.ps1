# usage: irun.ps1 <script.py> [args...] -- runs python in the interactive desktop session (/IT task as bowshock), waits, prints log.
Remove-Item C:\ras\irun.log -ErrorAction SilentlyContinue
schtasks /Delete /TN irun /F 2>$null | Out-Null
schtasks /Create /TN irun /RU bowshock /IT /SC ONCE /ST 23:59 /RL HIGHEST /F /TR "C:\ras\irun.cmd $($args -join ' ')" | Out-Null
schtasks /Run /TN irun | Out-Null
Start-Sleep 3
while ((schtasks /Query /TN irun /FO LIST | Select-String 'Status:\s+Running')) { Start-Sleep 2 }
Get-Content C:\ras\irun.log -ErrorAction SilentlyContinue
