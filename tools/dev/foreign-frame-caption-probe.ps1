# Reversible experiments on newly launched applications only.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out=Join-Path $root 'target/foreign-frame-caption-probe';New-Item -ItemType Directory -Force $out|Out-Null
Add-Type -AssemblyName System.Drawing,System.Windows.Forms
Add-Type -TypeDefinition @'
using System;using System.Drawing;using System.Runtime.InteropServices;
public static class CaptionProbe {
 [StructLayout(LayoutKind.Sequential)]public struct R{public int L,T,Right,B;public override string ToString(){return L+","+T+","+Right+","+B;}}
 [StructLayout(LayoutKind.Sequential)]public struct W{public uint Size;public R Window,Client;public uint Style,Ex,Status,Cx,Cy;public ushort Atom,Version;}
 [StructLayout(LayoutKind.Sequential)]public struct Options{public uint Flags,Mask;}
 [DllImport("user32.dll")]public static extern bool GetWindowInfo(IntPtr h,ref W w);
 [DllImport("user32.dll",EntryPoint="GetWindowLongPtrW")]public static extern IntPtr GetStyle(IntPtr h,int n);
 [DllImport("user32.dll",EntryPoint="SetWindowLongPtrW",SetLastError=true)]public static extern IntPtr SetStyle(IntPtr h,int n,IntPtr v);
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int height,uint f);
 [DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessageTimeout(IntPtr h,uint m,UIntPtr w,IntPtr l,uint f,uint t,out UIntPtr result);
 [DllImport("dwmapi.dll")]public static extern int DwmGetWindowAttribute(IntPtr h,uint a,out int v,uint size);
 [DllImport("dwmapi.dll")]public static extern int DwmSetWindowAttribute(IntPtr h,uint a,ref int v,uint size);
 [DllImport("dwmapi.dll")]public static extern int DwmFlush();
 [DllImport("uxtheme.dll")]public static extern int SetWindowThemeAttribute(IntPtr h,uint a,ref Options o,uint size);
 public static W Info(IntPtr h){var w=new W{Size=(uint)Marshal.SizeOf(typeof(W))};if(!GetWindowInfo(h,ref w))throw new Exception("No snapshot");return w;}
 public static void Save(IntPtr h,string path){var r=Info(h).Window;using(var b=new Bitmap(r.Right-r.L,r.B-r.T))using(var g=Graphics.FromImage(b)){g.CopyFromScreen(r.L,r.T,0,0,b.Size);b.Save(path,System.Drawing.Imaging.ImageFormat.Png);}}
 public static string Hit(IntPtr h,int x,int y){UIntPtr result;var l=new IntPtr(unchecked((int)(((uint)(ushort)y<<16)|(ushort)x)));return SendMessageTimeout(h,0x84,UIntPtr.Zero,l,3,100,out result)==IntPtr.Zero?"timeout":result.ToUInt64().ToString();}
}
'@ -ReferencedAssemblies System.Drawing
if(Get-Process foreign_frame -ErrorAction SilentlyContinue){throw 'Stop prototype before native drawing probes'}
$old=[CaptionProbe]::SetThreadDpiAwarenessContext([IntPtr](-4));$results=@()
try{foreach($name in @('notepad','charmap')){
 $p=Start-Process (Join-Path $env:WINDIR ('System32/'+$name+'.exe')) -PassThru;$h=[IntPtr]::Zero;$style=[IntPtr]::Zero;$policy=0
 try{
  try{[void]$p.WaitForInputIdle(7000)}catch{};Start-Sleep -Milliseconds 300;$p.Refresh();$h=$p.MainWindowHandle;if($h-eq[IntPtr]::Zero){throw 'No test window'}
  [void][CaptionProbe]::SetWindowPos($h,[IntPtr](-1),200,120,0,0,0x41);Start-Sleep -Milliseconds 250
  $style=[CaptionProbe]::GetStyle($h,-16);[void][CaptionProbe]::DwmGetWindowAttribute($h,2,[ref]$policy,4)
  $native=[CaptionProbe]::Info($h);[CaptionProbe]::Save($h,(Join-Path $out ($name+'-native.png')))
  $results+="$name native window=$($native.Window) client=$($native.Client) captionHit=$([CaptionProbe]::Hit($h,($native.Window.L+65),($native.Window.T+20)))"
   foreach($mode in @('no-caption-text','no-caption-icon-systemmenu','no-dwm-rendering','remove-WS_DLGFRAME','remove-WS_BORDER','remove-WS_CAPTION','remove-caption-preserve-client')){
   $o=New-Object CaptionProbe+Options;$o.Mask=7;$o.Flags=0;[void][CaptionProbe]::SetWindowThemeAttribute($h,1,[ref]$o,8);[void][CaptionProbe]::DwmSetWindowAttribute($h,2,[ref]$policy,4);[void][CaptionProbe]::SetStyle($h,-16,$style)
   $hr=0
   switch($mode){
    'no-caption-text'{$o.Flags=1;$hr=[CaptionProbe]::SetWindowThemeAttribute($h,1,[ref]$o,8)}
    'no-caption-icon-systemmenu'{$o.Flags=7;$hr=[CaptionProbe]::SetWindowThemeAttribute($h,1,[ref]$o,8)}
    'no-dwm-rendering'{$disabled=1;$hr=[CaptionProbe]::DwmSetWindowAttribute($h,2,[ref]$disabled,4)}
    'remove-WS_DLGFRAME'{[void][CaptionProbe]::SetStyle($h,-16,[IntPtr]($style.ToInt64()-band(-bnot 0x00400000)))}
    'remove-WS_BORDER'{[void][CaptionProbe]::SetStyle($h,-16,[IntPtr]($style.ToInt64()-band(-bnot 0x00800000)))}
    {$_ -in @('remove-WS_CAPTION','remove-caption-preserve-client')}{[void][CaptionProbe]::SetStyle($h,-16,[IntPtr]($style.ToInt64()-band(-bnot 0xc00000)))}
   }
   [void][CaptionProbe]::SetWindowPos($h,[IntPtr]::Zero,0,0,0,0,0x37);Start-Sleep -Milliseconds 250;[void][CaptionProbe]::DwmFlush()
   if($mode-eq'remove-caption-preserve-client'){$now=[CaptionProbe]::Info($h);$x=$native.Client.L-($now.Client.L-$now.Window.L);$y=$native.Client.T-($now.Client.T-$now.Window.T);$w=($native.Client.Right-$native.Client.L)+($now.Window.Right-$now.Client.Right)+($now.Client.L-$now.Window.L);$height=($native.Client.B-$native.Client.T)+($now.Window.B-$now.Client.B)+($now.Client.T-$now.Window.T);[void][CaptionProbe]::SetWindowPos($h,[IntPtr]::Zero,$x,$y,$w,$height,0x10);Start-Sleep -Milliseconds 250;[void][CaptionProbe]::DwmFlush()}
   $now=[CaptionProbe]::Info($h);[CaptionProbe]::Save($h,(Join-Path $out ($name+'-'+$mode+'.png')))
    $results+="$name $mode hr=$hr window=$($now.Window) client=$($now.Client) captionHit=$([CaptionProbe]::Hit($h,($native.Window.L+65),($native.Window.T+20)))"
    $results|Set-Content (Join-Path $out 'results.txt')
  }
 }finally{if($h-ne[IntPtr]::Zero){$o=New-Object CaptionProbe+Options;$o.Mask=7;[void][CaptionProbe]::SetWindowThemeAttribute($h,1,[ref]$o,8);[void][CaptionProbe]::DwmSetWindowAttribute($h,2,[ref]$policy,4);[void][CaptionProbe]::SetStyle($h,-16,$style);[void][CaptionProbe]::SetWindowPos($h,[IntPtr]::Zero,$native.Window.L,$native.Window.T,($native.Window.Right-$native.Window.L),($native.Window.B-$native.Window.T),0x37);Start-Sleep -Milliseconds 150;[CaptionProbe]::Save($h,(Join-Path $out ($name+'-restored.png')));$restored=[CaptionProbe]::Info($h);if($restored.Style-ne$native.Style){throw 'Native style did not restore'}};$p.Refresh();if(-not$p.HasExited){[void]$p.CloseMainWindow();[void]$p.WaitForExit(2000)}}
}}finally{[void][CaptionProbe]::SetThreadDpiAwarenessContext($old)}
$results|Set-Content (Join-Path $out 'results.txt');$results
