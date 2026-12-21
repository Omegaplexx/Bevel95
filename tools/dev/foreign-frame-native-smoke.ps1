# Isolated scroll-window regressions; never injects physical input.
param([switch]$All)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$exe=Join-Path $root 'target/x86_64-pc-windows-gnu/debug/examples/foreign_frame.exe'
$out=Join-Path $root 'target/foreign-frame-smoke'
New-Item -ItemType Directory -Force $out | Out-Null
Add-Type -AssemblyName System.Drawing,System.Windows.Forms
Add-Type -TypeDefinition @'
using System;using System.Collections.Generic;using System.Runtime.InteropServices;
public static class PassTest {
 [StructLayout(LayoutKind.Sequential)]public struct R{public int L,T,Rt,B;}
 [StructLayout(LayoutKind.Sequential)]public struct P{public int X,Y;}
 [StructLayout(LayoutKind.Sequential)]public struct W{public uint Size;public R Window,Client;public uint Style,ExStyle,Status,Cx,Cy;public ushort Atom,Version;}
 [StructLayout(LayoutKind.Sequential)]public struct S{public uint Size;public R Bar;public int Line,ThumbTop,ThumbBottom,Reserved;[MarshalAs(UnmanagedType.ByValArray,SizeConst=6)]public uint[] State;}
 public delegate bool Visitor(IntPtr h,IntPtr p);
 [DllImport("user32.dll")]public static extern bool EnumWindows(Visitor cb,IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr GetProp(IntPtr h,string n);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
 [DllImport("user32.dll")]public static extern bool GetWindowInfo(IntPtr h,ref W w);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool GetScrollBarInfo(IntPtr h,int obj,ref S s);
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int s,uint f);
 [DllImport("user32.dll")]public static extern IntPtr WindowFromPoint(P p);
 [DllImport("user32.dll",EntryPoint="GetWindowLongPtrW")]public static extern IntPtr Style(IntPtr h,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessageTimeout(IntPtr h,uint m,UIntPtr w,IntPtr l,uint f,uint t,out UIntPtr result);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,UIntPtr w,IntPtr l);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 public static IntPtr[] Strips(IntPtr target,uint owner){var list=new List<IntPtr>();EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&GetProp(h,"Bevel95.Target")==target)list.Add(h);return true;},IntPtr.Zero);return list.ToArray();}
 public static IntPtr Control(uint owner){IntPtr found=IntPtr.Zero;EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&GetProp(h,"Bevel95.Control")!=IntPtr.Zero)found=h;return true;},IntPtr.Zero);return found;}
 public static bool Intersects(R a,R b){return a.L<b.Rt&&b.L<a.Rt&&a.T<b.B&&b.T<a.B;}
 public static long Hit(IntPtr h,int x,int y){UIntPtr result;uint px=unchecked((ushort)x),py=unchecked((ushort)y);long packed=unchecked((int)((py<<16)|px));if(SendMessageTimeout(h,0x84,UIntPtr.Zero,new IntPtr(packed),3,100,out result)==IntPtr.Zero)throw new Exception("Hit-test timeout");return unchecked((long)result.ToUInt64());}
}
'@
function Rect-Of([IntPtr]$h){$r=New-Object PassTest+R;if(-not[PassTest]::GetWindowRect($h,[ref]$r)){throw 'No rectangle'};return $r}
function Info-Of([IntPtr]$h){$w=New-Object PassTest+W;$w.Size=[Runtime.InteropServices.Marshal]::SizeOf($w);if(-not[PassTest]::GetWindowInfo($h,[ref]$w)){throw 'No window snapshot'};return $w}
function Strips-Of([IntPtr]$h,[uint32]$owner){
 $ss=[PassTest]::Strips($h,$owner);if($ss.Count-ne5){throw "Expected 5 surfaces, got $($ss.Count)"}
 $inputs=0
 foreach($s in $ss){
  if(-not[PassTest]::IsWindowVisible($s)){throw 'Surface hidden'}
  if([PassTest]::GetProp($s,'Bevel95.Input')-ne[IntPtr]::Zero){$inputs++;if(([PassTest]::Style($s,-20).ToInt64()-band 0x20)-ne0){throw 'Button input is transparent'}}
  elseif(([PassTest]::Style($s,-20).ToInt64()-band 0x20)-eq0){throw 'Decorative strip intercepts mouse'}
 }
 if($inputs-ne1){throw "Expected 1 button input, found $inputs"}
 return $ss
}
function Save-Window([IntPtr]$h,[string]$name){
 $r=Rect-Of $h;$v=[System.Windows.Forms.SystemInformation]::VirtualScreen
 $area=[Drawing.Rectangle]::Intersect([Drawing.Rectangle]::new($r.L,$r.T,$r.Rt-$r.L,$r.B-$r.T),$v)
 $image=[Drawing.Bitmap]::new($area.Width,$area.Height);$g=[Drawing.Graphics]::FromImage($image)
 try{$g.CopyFromScreen($area.Location,[Drawing.Point]::Empty,$area.Size);$image.Save((Join-Path $out ($name+'.png')),[Drawing.Imaging.ImageFormat]::Png)}finally{$g.Dispose();$image.Dispose()}
}
$old=[PassTest]::SetThreadDpiAwarenessContext([IntPtr](-4));$app=$null;$runner=$null;$later=$null
try{
 if(Get-Process foreign_frame -ErrorAction SilentlyContinue){throw 'Another prototype is running; leave it untouched.'}
 $scratch=Join-Path $PSScriptRoot 'foreign-frame-scratch.ps1'
 $app=Start-Process powershell -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',$scratch) -PassThru -WindowStyle Hidden
 $limit=[DateTime]::UtcNow.AddSeconds(12);$h=[IntPtr]::Zero
 do{$app.Refresh();if($app.HasExited){throw 'Scratch host exited'};$h=$app.MainWindowHandle;if($h-eq[IntPtr]::Zero){Start-Sleep -Milliseconds 100}}while($h-eq[IntPtr]::Zero-and[DateTime]::UtcNow-lt$limit)
 if($h-eq[IntPtr]::Zero){throw 'No scratch window'}
 $original=Info-Of $h
 [void][PassTest]::SetWindowPos($h,[IntPtr](-1),120,100,700,500,0x40);Start-Sleep -Milliseconds 180;Save-Window $h 'scratch-native'
 $arguments=if($All){@('--all','--seconds','30')}else{@('--pid',$app.Id,'--seconds','30')}
 $runner=Start-Process $exe -ArgumentList $arguments -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $out 'pass-stdout.txt') -RedirectStandardError (Join-Path $out 'pass-stderr.txt');$runnerHandle=$runner.Handle
 Start-Sleep -Milliseconds 800;$runner.Refresh();if($runner.HasExited){throw(Get-Content (Join-Path $out 'pass-stderr.txt') -Raw)}
 $strips=Strips-Of $h $runner.Id;$top=$strips|Where-Object{[PassTest]::GetProp($_,'Bevel95.ButtonSize')-ne[IntPtr]::Zero}|Select-Object -First 1;$initialTop=Rect-Of $top
 Save-Window $h 'scratch-themed'
 $initialButtonSize=[PassTest]::GetProp($top,'Bevel95.ButtonSize')
 if($initialButtonSize-eq[IntPtr]::Zero){throw 'No compact button size'}
 foreach($height in @(250,600,180,450)){
  [void][PassTest]::SetWindowPos($h,[IntPtr]::Zero,0,0,700,$height,0x16);Start-Sleep -Milliseconds 160
  $strips=Strips-Of $h $runner.Id;$nowTop=Rect-Of $top
  if($nowTop.B-$nowTop.T-ne$initialTop.B-$initialTop.T){throw 'Caption height changed during height-only resize'}
  if([PassTest]::GetProp($top,'Bevel95.ButtonSize')-ne$initialButtonSize){throw 'Button size changed during height-only resize'}
  foreach($obj in @(-5,-6)){
   $s=New-Object PassTest+S;$s.Size=[Runtime.InteropServices.Marshal]::SizeOf($s)
   if(-not[PassTest]::GetScrollBarInfo($h,$obj,[ref]$s)){throw 'No scrollbar geometry'}
   foreach($strip in $strips){if([PassTest]::Intersects((Rect-Of $strip),$s.Bar)){throw "Overlay covers scrollbar $obj"}}
  }
 }
 foreach($width in @(300,160,120,80)){[void][PassTest]::SetWindowPos($h,[IntPtr]::Zero,0,0,$width,200,0x16);Start-Sleep -Milliseconds 140;$null=Strips-Of $h $runner.Id}
 Save-Window $h 'scratch-minimum'
 [void][PassTest]::SetWindowPos($h,[IntPtr]::Zero,120,100,700,500,0x10);Start-Sleep -Milliseconds 250
 $caption=Rect-Of $top
 if([PassTest]::Hit($h,$caption.L+60,$caption.T+20)-ne2){throw 'Original caption is not HTCAPTION'}
 foreach($s in (Strips-Of $h $runner.Id)){$r=Rect-Of $s;$expected=if([PassTest]::GetProp($s,'Bevel95.Input')-ne[IntPtr]::Zero){1}else{-1};if([PassTest]::Hit($s,$r.L+1,$r.T+1)-ne$expected){throw 'Unexpected decorative/button hit-test'}}
 $point=New-Object PassTest+P;$point.X=$caption.L+60;$point.Y=$caption.T+20
 if([PassTest]::WindowFromPoint($point)-ne$h){throw 'Mouse pick does not reach the original caption'}
 Write-Output 'WindowFromPoint reaches the original caption through the visible overlay.'
 [void][PassTest]::ShowWindow($h,6);Start-Sleep -Milliseconds 200
 foreach($s in [PassTest]::Strips($h,$runner.Id)){if([PassTest]::IsWindowVisible($s)){throw 'Strip visible while minimized'}}
 [void][PassTest]::ShowWindow($h,9);Start-Sleep -Milliseconds 250;$null=Strips-Of $h $runner.Id
 if($All){
  $later=Start-Process (Join-Path $env:WINDIR 'System32/charmap.exe') -PassThru;[void]$later.WaitForInputIdle(10000)
  $deadline=[DateTime]::UtcNow.AddSeconds(8);$found=$false
  do{$later.Refresh();$lh=$later.MainWindowHandle;if($lh-ne[IntPtr]::Zero-and[PassTest]::Strips($lh,$runner.Id).Count-eq5){$found=$true;break};Start-Sleep -Milliseconds 100}while([DateTime]::UtcNow-lt$deadline)
  if(-not$found){throw 'All-window discovery did not attach Character Map'}
  $null=Strips-Of $lh $runner.Id
  [void][PassTest]::SetWindowPos($lh,[IntPtr](-1),220,160,0,0,0x41);Start-Sleep -Milliseconds 200;Save-Window $lh 'charmap-themed'
 }
 $duplicate=Start-Process $exe -ArgumentList @('--all','--seconds','2') -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $out 'duplicate-stdout.txt') -RedirectStandardError (Join-Path $out 'duplicate-stderr.txt');$duplicateHandle=$duplicate.Handle
 if(-not$duplicate.WaitForExit(3000)-or$duplicate.ExitCode-ne0){throw 'Duplicate instance failed'}
 if((Get-Content (Join-Path $out 'duplicate-stdout.txt') -Raw)-notmatch'already running'){throw 'Missing duplicate explanation'}
 $current=Info-Of $h;if($current.Style-ne$original.Style-or($current.ExStyle-band(-bnot 8))-ne($original.ExStyle-band(-bnot 8))){throw 'Target styles changed'}
 $control=[PassTest]::Control($runner.Id);if($control-eq[IntPtr]::Zero){throw 'No control window'}
 [void][PassTest]::PostMessage($control,0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero)
 if(-not$runner.WaitForExit(5000)-or$runner.ExitCode-ne0){throw 'Shutdown failed'}
 if(-not[PassTest]::IsWindow($h)-or[PassTest]::IsWindow($top)){throw 'Leaked overlay or lost target'}
 $errors=Get-Content (Join-Path $out 'pass-stderr.txt') -Raw;if($errors){throw $errors}
 Write-Output "PASS all=${All}: scrollbars clear; stable height; minimum size; mouse pass-through; native hit-test; duplicate instance; hide/restore; shutdown."
 Get-Content (Join-Path $out 'pass-stdout.txt')
}finally{
 if($runner){$runner.Refresh();if(-not$runner.HasExited){$runner.Kill();$runner.WaitForExit()}}
 foreach($p in @($app,$later)){if($p){$p.Refresh();if(-not$p.HasExited){if(-not$p.CloseMainWindow()-and$p-eq$app){$p.Kill();$p.WaitForExit()}}}}
 [void][PassTest]::SetThreadDpiAwarenessContext($old)
}
