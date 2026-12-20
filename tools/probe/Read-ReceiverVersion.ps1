# Read-only: sends F0 (version query used by Cherry's updater) to the 8K receiver.
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class RxVer {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 public static byte[] Query(string path){
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) throw new IOException("open failed "+Marshal.GetLastWin32Error());
  using(var f=new FileStream(h,FileAccess.ReadWrite,65,true)){
   var req=new byte[65]; req[1]=0xF0;
   for(int i=0;i<4;i++){ var rsp=new byte[65]; var cts=new CancellationTokenSource(); var rd=f.ReadAsync(rsp,0,65,cts.Token);
    if(i==0){ f.Write(req,0,65); f.Flush(); }
    if(!rd.Wait(2000)){ cts.Cancel(); throw new TimeoutException("no reply"); }
    if(rsp[1]==0xF0){ var r=new byte[64]; Array.Copy(rsp,1,r,0,64); return r; } }
   throw new IOException("no matching reply"); } } }
'@
$dev = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^HID\\VID_046A&PID_0331&MI_03' } | Select-Object -First 1
if (-not $dev) { 'Receiver not found'; return }
$path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'
$r = [RxVer]::Query($path)
'USB chip: {0}.{1}{2}  radio chip: {3}  (raw {4})' -f $r[1], $r[2], $r[3], $r[4], [BitConverter]::ToString($r, 0, 12)


