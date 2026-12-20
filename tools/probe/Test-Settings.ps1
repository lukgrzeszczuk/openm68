# Change-and-restore tests for a Cherry Xtrfy M64/M68 Pro connected by cable:
# scroll acceleration, polling rate, and one inactive DPI stage.
# Each value is read back, then restored. The run stops at the first mismatch.
# Can send only reads 02/04/06/08/0F and writes 21/26/28 with checked values.
param([string]$SnapshotPath)

Add-Type -TypeDefinition @'
using System; using System.IO; using System.Runtime.InteropServices; using System.Threading; using Microsoft.Win32.SafeHandles;
public static class M68SettingsTest {
 static readonly byte[] Reads={0x02,0x04,0x06,0x08,0x0F};
 static readonly int[] Rates={125,250,500,1000,2000,4000,8000};
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
 static extern SafeFileHandle CreateFile(string n,uint a,uint s,IntPtr p,uint d,uint f,IntPtr t);
 static FileStream Open(string path){
  for(int i=0;;i++){
   var h=CreateFile(path,0xC0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero);
   if(!h.IsInvalid) return new FileStream(h,FileAccess.ReadWrite,65,true);
   int e=Marshal.GetLastWin32Error();
   if(i==9) throw new IOException("open failed, Win32 error "+e);
   Thread.Sleep(300); // the mouse may reconnect briefly after a change
  } }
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
 static void Send(string path,byte[] report){
  var req=new byte[65]; Array.Copy(report,0,req,1,report.Length);
  using(var f=Open(path)){ f.Write(req,0,65); f.Flush(); }
 }
 public static void SetAcceleration(string path,byte on){
  if(on>1) throw new ArgumentOutOfRangeException("on");
  Send(path,new byte[]{0x28,on});
 }
 public static void SetRate(string path,int hz){
  if(Array.IndexOf(Rates,hz)<0) throw new ArgumentOutOfRangeException("hz");
  Send(path,new byte[]{0x26,(byte)hz,(byte)(hz>>8)});
 }
 // values holds X,Y for each stage
 public static void SetStages(string path,int[] values){
  int n=values.Length/2;
  if(values.Length%2!=0||n<1||n>8) throw new ArgumentOutOfRangeException("values");
  var r=new byte[2+values.Length*2]; r[0]=0x21; r[1]=(byte)n;
  for(int i=0;i<values.Length;i++){
   if(values[i]<50||values[i]>26000) throw new ArgumentOutOfRangeException("values");
   r[2+2*i]=(byte)values[i]; r[3+2*i]=(byte)(values[i]>>8);
  }
  Send(path,r);
 } }
'@

$dev = Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -match '^HID\\VID_046A&PID_0335&MI_' } | Where-Object {
    (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName DEVPKEY_Device_HardwareIds).Data -contains 'HID_DEVICE_UP:0001_U:0000'
} | Select-Object -First 1
if (-not $dev) { Write-Output 'Mouse not found over cable (046A:0335).'; return }
$path = '\\?\' + $dev.InstanceId.Replace('\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}'

function Get-Hex([byte]$Command) { [BitConverter]::ToString([M68SettingsTest]::Query($path, $Command)) }
function Get-Acceleration { [int][M68SettingsTest]::Query($path, 0x08)[1] }
function Get-Rate { [int][BitConverter]::ToUInt16([M68SettingsTest]::Query($path, 0x06), 1) }
function Get-Stages {
    $r = [M68SettingsTest]::Query($path, 0x04)
    $v = for ($i = 0; $i -lt 2 * $r[1]; $i++) { [int][BitConverter]::ToUInt16($r, 3 + 2 * $i) }
    , [int[]]$v
}

# Runs one test; returns $true only if both the change and the restore were confirmed.
function Invoke-SettingTest($Name, $Old, $New, [scriptblock]$Read, [scriptblock]$Write) {
    $changed = $false; $restored = $false
    try {
        & $Write $New
        Start-Sleep -Milliseconds 800
        $now = & $Read
        $changed = ($now -join ',') -eq ($New -join ',')
        Write-Host ("{0}: wrote {1} / read {2} / match {3}" -f $Name, ($New -join ','), ($now -join ','), $changed)
    } catch { Write-Host "$Name failed: $($_.Exception.Message)" }
    finally {
        & $Write $Old
        Start-Sleep -Milliseconds 800
        $end = & $Read
        $restored = ($end -join ',') -eq ($Old -join ',')
        Write-Host ("{0}: restored to {1} / match {2}" -f $Name, ($end -join ','), $restored)
    }
    $changed -and $restored
}

$before = [ordered]@{}
foreach ($c in 0x02, 0x04, 0x06, 0x08) { $before['{0:X2}' -f $c] = Get-Hex $c }
if ($SnapshotPath) { $before | ConvertTo-Json | Out-File -FilePath $SnapshotPath -Encoding utf8 }

$accel = Get-Acceleration; $rate = Get-Rate; $stages = Get-Stages
$active = [M68SettingsTest]::Query($path, 0x04)[2]
if ($accel -gt 1 -or $rate -notin 125, 250, 500, 1000, 2000, 4000, 8000 -or $stages.Count -lt 6 -or $active -eq 2) {
    Write-Output 'Unexpected starting values; nothing was changed.'; return
}
$newRate = if ($rate -eq 500) { 1000 } else { 500 }
$newStages = [int[]]$stages.Clone(); $newStages[4] += 50; $newStages[5] += 50   # third stage

$ok = Invoke-SettingTest 'Scroll acceleration' $accel (1 - $accel) { Get-Acceleration } { param($v) [M68SettingsTest]::SetAcceleration($path, $v) }
if ($ok) { $ok = Invoke-SettingTest 'Polling rate' $rate $newRate { Get-Rate } { param($v) [M68SettingsTest]::SetRate($path, $v) } }
if ($ok) { $ok = Invoke-SettingTest 'DPI stages' $stages $newStages { Get-Stages } { param($v) [M68SettingsTest]::SetStages($path, $v) } }
Write-Output "All tests passed: $ok"
foreach ($c in 0x02, 0x04, 0x06, 0x08) { $k = '{0:X2}' -f $c; Write-Output "Reply $k identical to before: $((Get-Hex $c) -eq $before[$k])" }
Write-Output "Battery: $([M68SettingsTest]::Query($path, 0x0F)[1])%"
