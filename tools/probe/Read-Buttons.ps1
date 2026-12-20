# Read-only: reads the 9 stored button entries (command 0D) from a Cherry Xtrfy
# M64/M68 Pro connected by cable. Only 02 (version) and 0D can be sent, and the
# entry range is checked before sending: the firmware does not check it itself.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68Buttons {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 // Returns the 64-byte reply without the leading report ID, or throws.
 public static byte[] Query(string path,byte cmd,byte index,byte count){
  if(cmd!=0x02&&cmd!=0x0D) throw new ArgumentException("only 02 and 0D are allowed");
  if(cmd==0x0D&&(count<1||count>3||index+count>9)) throw new ArgumentException("entry range out of bounds");
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) throw new IOException("open failed, Win32 error "+Marshal.GetLastWin32Error());
  using(var f=new FileStream(h,FileAccess.ReadWrite,65,true)){
   var req=new byte[65]; req[1]=cmd;
   if(cmd==0x0D){ req[2]=index; req[3]=count; }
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
$v = [M68Buttons]::Query($path, 0x02, 0, 0)
Write-Output ('Firmware: {0}.{1}{2}' -f $v[1], $v[2], $v[3])
foreach ($start in 0, 3, 6) {
    $r = [M68Buttons]::Query($path, 0x0D, $start, 3)
    Write-Output ('  raw reply ' + [BitConverter]::ToString($r, 0, 28))
    for ($i = 0; $i -lt 3; $i++) {
        Write-Output ('Entry {0}: {1}' -f ($start + $i), [BitConverter]::ToString($r, 1 + 8 * $i, 8))
    }
}
