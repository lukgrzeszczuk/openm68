# Write test for a Cherry Xtrfy M64/M68 Pro connected by cable: switches to the next
# active DPI stage, verifies it, then restores the original stage.
# Can send only the read commands 02/04/06/08/0F and 22 (select DPI stage).
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68DpiTest {
 static readonly byte[] Reads={0x02,0x04,0x06,0x08,0x0F};
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 static FileStream Open(string path){
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) throw new IOException("open failed, Win32 error "+Marshal.GetLastWin32Error());
  return new FileStream(h,FileAccess.ReadWrite,65,true);
 }
 public static byte[] Query(string path,byte cmd){
  if(Array.IndexOf(Reads,cmd)<0) throw new ArgumentException("not a permitted read");
  using(var f=Open(path)){
   var req=new byte[65]; req[1]=cmd;
   for(int attempt=0;attempt<4;attempt++){
    var rsp=new byte[65]; var cts=new CancellationTokenSource();
    var read=f.ReadAsync(rsp,0,65,cts.Token);
    if(attempt==0){ f.Write(req,0,65); f.Flush(); }
    if(!read.Wait(2000)){ cts.Cancel(); throw new TimeoutException("no reply within 2 s"); }
    if(rsp[1]==cmd){ var r=new byte[64]; Array.Copy(rsp,1,r,0,64); return r; }
   }
   throw new IOException("no matching reply");
  } }
 public static void SelectStage(string path,byte index,byte count){
  if(count<1||count>8||index>=count) throw new ArgumentOutOfRangeException("index");
  using(var f=Open(path)){ var req=new byte[65]; req[1]=0x22; req[2]=index; f.Write(req,0,65); f.Flush(); }
 } }
'@
$dev = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^HID\\VID_046A&PID_0335&MI_' } | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_HardwareIds).Data -contains 'HID_DEVICE_UP:0001_U:0000'
} | Select-Object -First 1
if (-not $dev) { Write-Output 'Mouse not found over cable (046A:0335).'; return }
$path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'

function Get-Hex([byte]$Command) { [BitConverter]::ToString([M68DpiTest]::Query($path, $Command)) }
function Get-Stage { $r = [M68DpiTest]::Query($path, 0x04); [pscustomobject]@{ Count = $r[1]; Index = $r[2]; Dpi = [BitConverter]::ToUInt16($r, 3 + 4 * $r[2]) } }

$before = @{}
foreach ($c in 0x02, 0x04, 0x06, 0x08) { $before[$c] = Get-Hex $c }
$start = Get-Stage
$target = ($start.Index + 1) % $start.Count
Write-Output "Start:    index $($start.Index), $($start.Dpi) DPI"
try {
    [M68DpiTest]::SelectStage($path, $target, $start.Count)
    Start-Sleep -Milliseconds 500
    $now = Get-Stage
    Write-Output "Changed:  index $($now.Index), $($now.Dpi) DPI (expected index $target)"
} finally {
    [M68DpiTest]::SelectStage($path, $start.Index, $start.Count)
    Start-Sleep -Milliseconds 500
    $end = Get-Stage
    Write-Output "Restored: index $($end.Index), $($end.Dpi) DPI"
}
foreach ($c in 0x02, 0x04, 0x06, 0x08) {
    Write-Output ('Reply {0:X2} identical to before: {1}' -f $c, ((Get-Hex $c) -eq $before[$c]))
}
Write-Output "Battery:  $([M68DpiTest]::Query($path, 0x0F)[1])%"
