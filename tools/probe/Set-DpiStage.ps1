# Selects the active DPI stage by its DPI value on a Cherry Xtrfy M64/M68 Pro over cable.
# Without -Dpi it only shows the current state. Sends only 04 (read) and 22 (select stage).
param([int]$Dpi)

Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68Stage {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 static FileStream Open(string path){
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) throw new IOException("open failed, Win32 error "+Marshal.GetLastWin32Error());
  return new FileStream(h,FileAccess.ReadWrite,65,true);
 }
 public static byte[] ReadStages(string path){
  using(var f=Open(path)){
   var req=new byte[65]; req[1]=0x04;
   for(int attempt=0;attempt<4;attempt++){
    var rsp=new byte[65]; var cts=new CancellationTokenSource();
    var read=f.ReadAsync(rsp,0,65,cts.Token);
    if(attempt==0){ f.Write(req,0,65); f.Flush(); }
    if(!read.Wait(2000)){ cts.Cancel(); throw new TimeoutException("no reply within 2 s"); }
    if(rsp[1]==0x04){ var r=new byte[64]; Array.Copy(rsp,1,r,0,64); return r; }
   }
   throw new IOException("no matching reply");
  } }
 public static void Select(string path,byte index,byte count){
  if(count<1||count>8||index>=count) throw new ArgumentOutOfRangeException("index");
  using(var f=Open(path)){ var req=new byte[65]; req[1]=0x22; req[2]=index; f.Write(req,0,65); f.Flush(); }
 } }
'@
$dev = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^HID\\VID_046A&PID_0335&MI_' } | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_HardwareIds).Data -contains 'HID_DEVICE_UP:0001_U:0000'
} | Select-Object -First 1
if (-not $dev) { Write-Output 'Mouse not found over cable (046A:0335).'; return }
$path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'

function Get-State {
    $r = [M68Stage]::ReadStages($path)
    $v = for ($i = 0; $i -lt $r[1]; $i++) { [int][BitConverter]::ToUInt16($r, 3 + 4 * $i) }
    [pscustomobject]@{ Count = $r[1]; Index = $r[2]; Active = $v[$r[2]]; Stages = [int[]]$v }
}
$s = Get-State
Write-Output "Active: $($s.Active) DPI (index $($s.Index)); stages: $($s.Stages -join ', ')"
if ($Dpi) {
    $i = [Array]::IndexOf($s.Stages, $Dpi)
    if ($i -lt 0) { Write-Output "$Dpi is not one of the stages; nothing was changed."; return }
    [M68Stage]::Select($path, $i, $s.Count)
    Start-Sleep -Seconds 3   # leave time for the mouse to save it
    $s = Get-State
    Write-Output "Now active: $($s.Active) DPI (index $($s.Index))"
}
