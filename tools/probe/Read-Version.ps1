# Reads the firmware version from a Cherry Xtrfy M64/M68 Pro over cable.
# The 8K receiver also replies, but only with a generic acknowledgement, not its version.
# Deliberately sends only command 0x02, the same read that Cherry's updater performs
# on startup. Do not add other bytes here: 0x20 reboots the device into update mode.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68Probe {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 public static string ReadVersion(string path){
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) return "open failed, Win32 error "+Marshal.GetLastWin32Error();
  using(var f=new FileStream(h,FileAccess.ReadWrite,65,true)){
   var req=new byte[65]; req[1]=0x02;
   var rsp=new byte[65];
   var cts=new CancellationTokenSource();
   var read=f.ReadAsync(rsp,0,65,cts.Token);
   f.Write(req,0,65); f.Flush();
   if(!read.Wait(2000)){ cts.Cancel(); return "no reply within 2 s"; }
   return "reply ("+read.Result+" bytes): "+BitConverter.ToString(rsp,0,16);
  } } }
'@
$found = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^HID\\VID_046A&PID_03(31|35)&MI_' }
$targets = $found | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_HardwareIds).Data -contains 'HID_DEVICE_UP:0001_U:0000'
}
if (-not $targets) { Write-Output 'No M64/M68 Pro configuration interface found.'; return }
foreach ($t in $targets) {
    $path = '\\?\' + $t.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
    Write-Output $t.InstanceId
    Write-Output ('  ' + [M68Probe]::ReadVersion($path))
}
