# Newly launched applications only. No settings are committed in their dialogs.
param([string[]]$Programs=@('notepad','charmap','winver','odbcad32','SystemPropertiesAdvanced'))
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out=Join-Path $root 'target/foreign-frame-app-gallery'
New-Item -ItemType Directory -Force $out | Out-Null
Add-Type -AssemblyName System.Drawing,System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms -TypeDefinition @'
using System;using System.Collections.Generic;using System.Drawing;using System.Drawing.Imaging;using System.Runtime.InteropServices;using System.Text;using System.Windows.Forms;
public static class FrameGallery {
 [StructLayout(LayoutKind.Sequential)]public struct P{public int X,Y;}
 [StructLayout(LayoutKind.Sequential)]public struct MI{public int X,Y;public uint Data,Flags,Time;public UIntPtr Extra;}
 [StructLayout(LayoutKind.Explicit)]public struct IU{[FieldOffset(0)]public MI Mouse;}
 [StructLayout(LayoutKind.Sequential)]public struct INPUT{public uint Type;public IU Value;}
 [StructLayout(LayoutKind.Sequential)]public struct R {public int L,T,Right,B;public override string ToString(){return L+","+T+","+Right+","+B;}}
 [StructLayout(LayoutKind.Sequential)]public struct W {public uint Size;public R Window,Client;public uint Style,Ex,Status,Cx,Cy;public ushort Atom,Version;}
 public delegate bool E(IntPtr h,IntPtr p);
 [DllImport("user32.dll")]public static extern bool EnumWindows(E cb,IntPtr p);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
 [DllImport("user32.dll")]public static extern bool GetWindowInfo(IntPtr h,ref W w);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int s,uint f);
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern IntPtr WindowFromPoint(P p);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern bool GetCursorPos(out P p);
 [DllImport("user32.dll")]public static extern uint SendInput(uint n,INPUT[] a,int size);
 [DllImport("dwmapi.dll")]public static extern int DwmFlush();
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,UIntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr GetProp(IntPtr h,string n);
 [DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("dwmapi.dll")]public static extern int DwmGetWindowAttribute(IntPtr h,uint a,out R r,uint size);
 public static IntPtr[] Windows(uint owner){var a=new List<IntPtr>();EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&IsWindowVisible(h))a.Add(h);return true;},IntPtr.Zero);return a.ToArray();}
 public static IntPtr[] Overlays(IntPtr target,uint owner){var a=new List<IntPtr>();EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&GetProp(h,"Bevel95.Target")==target)a.Add(h);return true;},IntPtr.Zero);return a.ToArray();}
 public static IntPtr Control(uint owner){IntPtr result=IntPtr.Zero;EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&GetProp(h,"Bevel95.Control")!=IntPtr.Zero)result=h;return true;},IntPtr.Zero);return result;}
 public static W Info(IntPtr h){var w=new W{Size=(uint)Marshal.SizeOf(typeof(W))};GetWindowInfo(h,ref w);return w;}
 public static bool Activate(IntPtr h){R r;GetWindowRect(h,out r);var p=new P{X=r.L+70,Y=r.T+20};if(WindowFromPoint(p)!=h)return false;P old;GetCursorPos(out old);SetCursorPos(p.X,p.Y);foreach(uint f in new uint[]{2,4}){var a=new[]{new INPUT{Value=new IU{Mouse=new MI{Flags=f}}}};if(SendInput(1,a,Marshal.SizeOf(typeof(INPUT)))!=1)throw new Exception("Cannot activate own test target");}SetCursorPos(old.X,old.Y);return true;}
 public static void Save(IntPtr h,string path){R r;GetWindowRect(h,out r);var area=Rectangle.Intersect(new Rectangle(r.L-3,r.T-3,r.Right-r.L+6,r.B-r.T+6),SystemInformation.VirtualScreen);using(var b=new Bitmap(area.Width,area.Height))using(var g=Graphics.FromImage(b)){g.CopyFromScreen(area.Location,Point.Empty,area.Size);b.Save(path,ImageFormat.Png);}}
}
'@
$old=[FrameGallery]::SetThreadDpiAwarenessContext([IntPtr](-4));$runner=$null;$apps=@();$rows=@()
try{
 if(Get-Process foreign_frame -ErrorAction SilentlyContinue){throw 'Another prototype is running'}
 $exe=Join-Path $root 'target/x86_64-pc-windows-gnu/debug/examples/foreign_frame.exe'
 $runner=Start-Process $exe -ArgumentList @('--all','--seconds','150') -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $out 'stdout.txt') -RedirectStandardError (Join-Path $out 'stderr.txt');$runnerHandle=$runner.Handle
 foreach($name in $Programs){
  $p=Start-Process (Join-Path $env:WINDIR ('System32/'+$name+'.exe')) -PassThru;$apps+=,$p
  try{[void]$p.WaitForInputIdle(7000)}catch{}
  $deadline=[DateTime]::UtcNow.AddSeconds(6);$h=[IntPtr]::Zero
  do{$all=@([FrameGallery]::Windows([uint32]$p.Id));if($all.Count){$h=$all[0];break};Start-Sleep -Milliseconds 100}while([DateTime]::UtcNow-lt$deadline)
  if($h-eq[IntPtr]::Zero){$rows+="${name}: no visible window in launched process pid=$($p.Id)";continue}
  [void][FrameGallery]::SetWindowPos($h,[IntPtr](-1),180,100,0,0,0x41);[void][FrameGallery]::SetForegroundWindow($h);Start-Sleep -Milliseconds 550
  $activated=[FrameGallery]::Activate($h);Start-Sleep -Milliseconds 240;[void][FrameGallery]::DwmFlush()
  [FrameGallery]::Save($h,(Join-Path $out ($name+'-normal.png')))
  $ss=@([FrameGallery]::Overlays($h,$runner.Id));$info=[FrameGallery]::Info($h);$text=[Text.StringBuilder]::new(512);[void][FrameGallery]::GetWindowText($h,$text,512)
  $rows+="${name}: pid=$($p.Id) overlays=$($ss.Count) activated=$activated title=$text window=$($info.Window) client=$($info.Client) borders=$($info.Cx)/$($info.Cy)"
  foreach($surface in $ss){$r=New-Object FrameGallery+R;[void][FrameGallery]::GetWindowRect($surface,[ref]$r);$rows+="  surface=$surface rect=$r input=$([FrameGallery]::GetProp($surface,'Bevel95.Input'))"}
  [void][FrameGallery]::SetWindowPos($h,[IntPtr](-1),260,150,0,0,0x41);Start-Sleep -Milliseconds 200;[FrameGallery]::Save($h,(Join-Path $out ($name+'-moved.png')))
  if($info.Style-band0x20000){[void][FrameGallery]::ShowWindow($h,6);Start-Sleep -Milliseconds 220;foreach($s in $ss){if([FrameGallery]::IsWindowVisible($s)){throw "$name overlay remains minimized"}};[void][FrameGallery]::ShowWindow($h,9);Start-Sleep -Milliseconds 350;[FrameGallery]::Save($h,(Join-Path $out ($name+'-restored.png')))}
  [void][FrameGallery]::PostMessage($h,0x10,[UIntPtr]::Zero,[IntPtr]::Zero);Start-Sleep -Milliseconds 180
 }
 $control=[FrameGallery]::Control($runner.Id);[void][FrameGallery]::PostMessage($control,0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero);if(-not$runner.WaitForExit(5000)){throw 'Gallery shutdown failed'}
 $rows|Add-Content (Join-Path $out 'results.txt');$rows
 $errors=Get-Content (Join-Path $out 'stderr.txt') -Raw;if($errors){throw $errors}
}finally{
 if($runner){$runner.Refresh();if(-not$runner.HasExited){$control=[FrameGallery]::Control($runner.Id);[void][FrameGallery]::PostMessage($control,0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero);if(-not$runner.WaitForExit(3000)){$runner.Kill();$runner.WaitForExit()}}}
 foreach($p in $apps){$p.Refresh();if(-not$p.HasExited){foreach($h in [FrameGallery]::Windows($p.Id)){[void][FrameGallery]::PostMessage($h,0x10,[UIntPtr]::Zero,[IntPtr]::Zero)}}}
 [void][FrameGallery]::SetThreadDpiAwarenessContext($old)
}
