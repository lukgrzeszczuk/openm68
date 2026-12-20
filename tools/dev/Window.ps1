# Helpers for checking the settings window during development. Dot-source or invoke
# as a script block. Only ever looks at the OpenM68 window.
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class DevWindow {
 [StructLayout(LayoutKind.Sequential)] struct RECT { public int L,T,R,B; }
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
 [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
 static DevWindow(){ SetProcessDpiAwarenessContext((IntPtr)(-4)); }
 public static IntPtr Find(){ return FindWindowW("Window Class","OpenM68"); }
 public static uint Dpi(){ return GetDpiForWindow(Find()); }
 public static string Capture(string file){
  var h=Find(); if(h==IntPtr.Zero) return "window not found";
  RECT r; GetWindowRect(h,out r);
  using(var b=new Bitmap(r.R-r.L,r.B-r.T)) using(var g=Graphics.FromImage(b)){
   var dc=g.GetHdc(); PrintWindow(h,dc,2); g.ReleaseHdc(dc); b.Save(file);
   return b.Width+"x"+b.Height+" at "+Dpi()+" dpi"; } }
 // Coordinates are relative to the window's content, in physical pixels.
 public static void Click(int x,int y){
  var h=Find(); var l=(IntPtr)((y<<16)|(x&0xFFFF));
  PostMessageW(h,0x200,IntPtr.Zero,l); System.Threading.Thread.Sleep(60);
  PostMessageW(h,0x201,(IntPtr)1,l); System.Threading.Thread.Sleep(60); PostMessageW(h,0x202,IntPtr.Zero,l);
 }
 [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint c,uint t);
 public static void Key(int vk){
  var h=Find(); long scan=MapVirtualKeyW((uint)vk,0);
  if(vk>=0x21&&vk<=0x28) scan|=0x100; // arrow and navigation keys are extended
  PostMessageW(h,0x100,(IntPtr)vk,(IntPtr)(1|(scan<<16))); System.Threading.Thread.Sleep(40);
  PostMessageW(h,0x101,(IntPtr)vk,(IntPtr)(1|(scan<<16)|0xC0000000L)); System.Threading.Thread.Sleep(40);
 }
 public static void Type(string digits){ foreach(var c in digits) Key(c); }
 public static void Close(){ PostMessageW(Find(),0x10,IntPtr.Zero,IntPtr.Zero); }
}
'@
