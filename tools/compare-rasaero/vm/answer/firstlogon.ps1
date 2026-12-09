# Runs once at first logon from the answer ISO. Log: C:\setup.log
Start-Transcript -Path C:\setup.log -Append
$ErrorActionPreference = 'Continue'
# power / lock / display
powercfg /change standby-timeout-ac 0; powercfg /change monitor-timeout-ac 0; powercfg /change hibernate-timeout-ac 0; powercfg /hibernate off
New-Item -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Personalization' -Force | Out-Null
Set-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Personalization' NoLockScreen 1 -Type DWord
New-Item -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Control Panel\Desktop' -Force | Out-Null
Set-ItemProperty 'HKCU:\Control Panel\Desktop' ScreenSaveActive 0
Set-ItemProperty 'HKCU:\Control Panel\Desktop' ScreenSaverIsSecure 0
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' InactivityTimeoutSecs 0 -Type DWord
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon' AutoAdminLogon 1
# guest drivers + agent from the virtio ISO
foreach($d in 'D','E','F','G'){ if(Test-Path "${d}:\virtio-win-gt-x64.msi"){ Start-Process msiexec "/i ${d}:\virtio-win-gt-x64.msi /qn /norestart ADDLOCAL=ALL" -Wait; Start-Process msiexec "/i ${d}:\guest-agent\qemu-ga-x86_64.msi /qn /norestart" -Wait; break } }
# OpenSSH server
for($i=0;$i -lt 10;$i++){ try { Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0 -ErrorAction Stop; break } catch { Start-Sleep 20 } }
Set-Service sshd -StartupType Automatic; Start-Service sshd
New-NetFirewallRule -Name sshd -DisplayName 'OpenSSH Server' -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22 -ErrorAction SilentlyContinue
New-ItemProperty -Path 'HKLM:\SOFTWARE\OpenSSH' -Name DefaultShell -Value 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' -PropertyType String -Force
$k = @'
@@SSHKEY@@
'@
Set-Content -Path C:\ProgramData\ssh\administrators_authorized_keys -Value $k.Trim() -Encoding ascii
icacls C:\ProgramData\ssh\administrators_authorized_keys /inheritance:r /grant 'Administrators:F' 'SYSTEM:F'
# display 1920x1080 (std VGA driver: set via registry at next boot; also set now if possible)
Add-Type -TypeDefinition @'
using System;using System.Runtime.InteropServices;
public class Disp{[StructLayout(LayoutKind.Sequential,CharSet=CharSet.Ansi)]public struct DM{[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string n;public short sv,dv,sz,de;public int f;public int px,py,o,fo;public short c,cl,yr,tt,col;[MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string fn;public short lp;public int bpp,w,h,df,fq,i1,i2,i3,i4,i5,i6,i7,i8;}
[DllImport("user32.dll")]public static extern int ChangeDisplaySettings(ref DM d,int f);}
'@ -ErrorAction SilentlyContinue
$dm = New-Object Disp+DM; $dm.sz=[Runtime.InteropServices.Marshal]::SizeOf($dm); $dm.bpp=32;$dm.w=1920;$dm.h=1080;$dm.f=0x1C0000
[Disp]::ChangeDisplaySettings([ref]$dm,1) | Out-Null
New-Item C:\Done.txt -Value (Get-Date) | Out-Null
Stop-Transcript
