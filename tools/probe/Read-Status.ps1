# Read-only status check for a Cherry Xtrfy M64/M68 Pro connected by cable.
# Only the commands in the allowlist can be sent; none of them changes a setting.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68Status {
 static readonly byte[] Allowed={0x02,0x04,0x06,0x08,0x0F};
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 // Returns the 64-byte report without the leading report ID, or throws.
 public static byte[] Query(string path,byte cmd){
  if(Array.IndexOf(Allowed,cmd)<0) throw new ArgumentException("command not in read-only allowlist");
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
Write-Output $dev.InstanceId
foreach ($c in 0x02, 0x04, 0x06, 0x08, 0x0F) {
    try {
        $r = [M68Status]::Query($path, $c)
        $text = switch ($c) {
            0x02 { 'Firmware: {0}.{1}{2}' -f $r[1], $r[2], $r[3] }
            0x04 {
                $s = for ($i = 0; $i -lt [Math]::Min([int]$r[1], 8); $i++) {
                    '{0}x{1}' -f [BitConverter]::ToUInt16($r, 3 + 4 * $i), [BitConverter]::ToUInt16($r, 5 + 4 * $i)
                }
                'DPI: {0} stages, active index {1}: {2}' -f $r[1], $r[2], ($s -join ', ')
            }
            0x06 { 'Polling rate: {0} Hz' -f [BitConverter]::ToUInt16($r, 1) }
            0x08 { 'Scroll acceleration: {0}' -f $r[1] }
            0x0F { 'Battery: {0}%' -f $r[1] }
        }
        Write-Output $text
        Write-Output ('  raw ' + [BitConverter]::ToString($r, 0, 40))
    } catch { Write-Output ('Command {0:X2}: {1}' -f $c, $_.Exception.InnerException.Message) }
}
