# Read-only: reads the on/off options 07 (MotionSync), 08 (scroll acceleration) and
# 09 (unused) from a Cherry Xtrfy M64/M68 Pro connected by cable. Only the read
# commands 02, 07, 08 and 09 can be sent.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68Options {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 // Returns the 64-byte reply without the leading report ID, or throws.
 public static byte[] Query(string path,byte cmd){
  if(cmd!=0x02&&cmd!=0x07&&cmd!=0x08&&cmd!=0x09) throw new ArgumentException("only 02, 07, 08 and 09 are allowed");
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) throw new IOException("open failed, Win32 error "+Marshal.GetLastWin32Error());
  using(var f=new FileStream(h,FileAccess.ReadWrite,65,true)){
   var req=new byte[65]; req[1]=cmd;
   for(int attempt=0;attempt<4;attempt++){
    var rsp=new byte[65]; var cts=new CancellationTokenSource();
    var read=f.ReadAsync(rsp,0,65,cts.Token);
    if(attempt==0){ f.Write(req,0,65); f.Flush(); }
    if(!read.Wait(2000)){ cts.Cancel(); throw new TimeoutException("no reply within 2 s"); }
    if(rsp[1]==cmd){ var r=new byte[64]; Array.Copy(rsp,1,r,0,64); return r; }
   }
   throw new IOException("no matching reply");
  } } }
'@
$dev = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^HID\\VID_046A&PID_0335&MI_' } | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_HardwareIds).Data -contains 'HID_DEVICE_UP:0001_U:0000'
} | Select-Object -First 1
if (-not $dev) { Write-Output 'Mouse not found over cable (046A:0335).'; return }
$path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
$v = [M68Options]::Query($path, 0x02)
Write-Output ('Firmware: {0}.{1}{2}' -f $v[1], $v[2], $v[3])
foreach ($o in @(@(0x07, 'MotionSync'), @(0x08, 'Scroll acceleration'), @(0x09, 'Unused option'))) {
    $r = [M68Options]::Query($path, [byte]$o[0])
    Write-Output ('{0:X2} {1}: {2}  (raw {3})' -f $o[0], $o[1], $r[1], [BitConverter]::ToString($r, 0, 4))
}
