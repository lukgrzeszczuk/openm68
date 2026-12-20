# Tests whether the 8K receiver (046A:0331) passes settings commands to the mouse.
# Runs only when the mouse is NOT connected by cable. Sends a fixed list of requests:
# reads 04 and 06, the same read through the 40 pass-through, and, with -Write,
# 22 04 (select the fifth DPI stage) directly and through the pass-through.
param([switch]$Write)

Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68Wireless {
 static readonly string[] Allowed={"04","06","40-00-06","22-04","40-00-22-04"};
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 // Sends one request and returns every reply that arrives within the time limit.
 public static string[] Exchange(string path,byte[] request,int ms){
  if(Array.IndexOf(Allowed,BitConverter.ToString(request))<0) throw new ArgumentException("request not allowed");
  var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
  if(h.IsInvalid) throw new IOException("open failed, Win32 error "+Marshal.GetLastWin32Error());
  var replies=new List<string>();
  using(var f=new FileStream(h,FileAccess.ReadWrite,65,true)){
   var req=new byte[65]; Array.Copy(request,0,req,1,request.Length);
   var end=DateTime.UtcNow.AddMilliseconds(ms); bool sent=false;
   while(true){
    var rsp=new byte[65]; var cts=new CancellationTokenSource();
    var read=f.ReadAsync(rsp,0,65,cts.Token);
    if(!sent){ f.Write(req,0,65); f.Flush(); sent=true; }
    int left=(int)(end-DateTime.UtcNow).TotalMilliseconds;
    if(left<=0||!read.Wait(left)){ cts.Cancel(); break; }
    replies.Add(BitConverter.ToString(rsp,1,24));
   } }
  return replies.ToArray();
 } }
'@
$present = Get-PnpDevice -PresentOnly | Where-Object InstanceId -match '^HID\\VID_046A&PID_03(31|35)&MI_'
if ($present | Where-Object InstanceId -match 'PID_0335') {
    Write-Output 'The mouse is still connected by cable (046A:0335). Nothing was sent.'; return
}
$dev = $present | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_HardwareIds).Data -contains 'HID_DEVICE_UP:0001_U:0000'
} | Select-Object -First 1
if (-not $dev) { Write-Output 'Receiver not found (046A:0331).'; return }
$path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'

$requests = @( , [byte[]](0x04)) + @( , [byte[]](0x06)) + @( , [byte[]](0x40, 0x00, 0x06))
if ($Write) { $requests += @( , [byte[]](0x22, 0x04)) + @( , [byte[]](0x40, 0x00, 0x22, 0x04)) }
foreach ($q in $requests) {
    Write-Output ('Sent ' + [BitConverter]::ToString($q))
    $r = [M68Wireless]::Exchange($path, $q, 1500)
    if ($r) { $r | ForEach-Object { Write-Output "  reply $_" } } else { Write-Output '  no reply' }
}
