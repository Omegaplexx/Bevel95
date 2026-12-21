# Captures only this script's new scratch window; leaves existing applications alone.
param([switch]$All,[switch]$Physical,[switch]$Notepad,[switch]$Charmap,[string]$Theme='win98')
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$exe=Join-Path $root 'target/x86_64-pc-windows-gnu/debug/examples/foreign_frame.exe'
$out=Join-Path $root 'target/foreign-frame-visual'
if($Notepad){$out=Join-Path $root 'target/foreign-frame-notepad-visual'}
if($Charmap){$out=Join-Path $root 'target/foreign-frame-charmap-visual'}
if($Theme-ne'win98'){$out+='-'+$Theme}
New-Item -ItemType Directory -Force $out | Out-Null
Add-Type -AssemblyName System.Drawing,System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms -TypeDefinition @'
using System;using System.Collections.Generic;using System.Drawing;using System.Drawing.Imaging;using System.Runtime.InteropServices;using System.Windows.Forms;
public static class VisualFrame {
 [StructLayout(LayoutKind.Sequential)]public struct MouseInput {public int X,Y;public uint Data,Flags,Time;public UIntPtr Extra;}
 [StructLayout(LayoutKind.Explicit)]public struct InputUnion {[FieldOffset(0)]public MouseInput Mouse;}
 [StructLayout(LayoutKind.Sequential)]public struct Input {public uint Type;public InputUnion Value;}
 [StructLayout(LayoutKind.Sequential)]public struct R {public int L,T,Right,B;}
 [StructLayout(LayoutKind.Sequential)]public struct P {public int X,Y;}
 public delegate bool Visitor(IntPtr h,IntPtr p);
 [DllImport("user32.dll")]public static extern bool EnumWindows(Visitor v,IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr GetProp(IntPtr h,string name);
 [DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
 [DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);
 [DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int s,uint flags);
 [DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")]public static extern bool GetCursorPos(out P p);
 [DllImport("user32.dll")]public static extern uint SendInput(uint n,Input[] inputs,int size);
 [DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")]public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")]public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
 [DllImport("user32.dll")]public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")]public static extern IntPtr WindowFromPoint(P p);
 [DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint msg,UIntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,UIntPtr w,IntPtr l,uint flags,uint timeout,out UIntPtr result);
 public static IntPtr[] Overlays(IntPtr target,uint owner) {var a=new List<IntPtr>();EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&GetProp(h,"Bevel95.Target")==target)a.Add(h);return true;},IntPtr.Zero);return a.ToArray();}
 public static IntPtr Control(uint owner) {IntPtr found=IntPtr.Zero;EnumWindows((h,p)=>{uint id;GetWindowThreadProcessId(h,out id);if(id==owner&&GetProp(h,"Bevel95.Control")!=IntPtr.Zero)found=h;return true;},IntPtr.Zero);return found;}
 public static IntPtr Packed(int x,int y){return new IntPtr(unchecked((int)(((uint)(ushort)y<<16)|(ushort)x)));}
 public static void Mouse(uint flags){var a=new[]{new Input{Type=0,Value=new InputUnion{Mouse=new MouseInput{Flags=flags}}}};if(SendInput(1,a,Marshal.SizeOf(typeof(Input)))!=1)throw new Exception("Mouse input rejected");}
 public static void Save(IntPtr h,string path,bool caption) {
  R r;if(!GetWindowRect(h,out r))throw new Exception("No screenshot bounds");
  var area=Rectangle.Intersect(new Rectangle(r.L,r.T,r.Right-r.L,caption?Math.Min(110,r.B-r.T):r.B-r.T),SystemInformation.VirtualScreen);
  if(area.Width<=0||area.Height<=0)throw new Exception("Scratch outside display");
  using(var b=new Bitmap(area.Width,area.Height,PixelFormat.Format32bppArgb)) {using(var g=Graphics.FromImage(b))g.CopyFromScreen(area.Location,Point.Empty,area.Size);b.Save(path,ImageFormat.Png);}
 }
 public static long Difference(string a,string b,int rows) {using(var x=new Bitmap(a))using(var y=new Bitmap(b)){if(x.Size!=y.Size)throw new Exception("Different image sizes");long changed=0;for(int j=0;j<Math.Min(rows,x.Height);j++)for(int i=0;i<x.Width;i++)if(x.GetPixel(i,j)!=y.GetPixel(i,j))changed++;return changed;}}
 public static long CaptionDifference(string a,string b,int left,int right,int rows) {using(var x=new Bitmap(a))using(var y=new Bitmap(b)){if(x.Size!=y.Size)throw new Exception("Different image sizes");long changed=0;for(int j=0;j<Math.Min(rows,x.Height);j++)for(int i=Math.Max(0,left);i<Math.Min(right,x.Width);i++)if(x.GetPixel(i,j)!=y.GetPixel(i,j))changed++;return changed;}}
 public static string FrameHash(IntPtr h) {R r;GetWindowRect(h,out r);using(var b=new Bitmap(1,1))using(var g=Graphics.FromImage(b)){g.CopyFromScreen(new Point(Math.Max(0,r.L+4),Math.Max(0,r.T+12)),Point.Empty,new Size(1,1));return b.GetPixel(0,0).ToArgb().ToString("X8");}}
}
'@
function Rect-Of([IntPtr]$h){$r=New-Object VisualFrame+R;if(-not[VisualFrame]::GetWindowRect($h,[ref]$r)){throw 'No window rectangle'};return $r}
function Save-State([string]$name,[switch]$Caption){Start-Sleep -Milliseconds 120;[VisualFrame]::Save($script:h,(Join-Path $out ($name+'.png')),$Caption);Write-Output ('Screenshot: '+$name)}
function Overlay-Input {
 $ss=@([VisualFrame]::Overlays($script:h,$script:runner.Id));if($ss.Count-ne5){throw "Expected 5 surfaces, found $($ss.Count)"}
 foreach($s in $ss){if(-not[VisualFrame]::IsWindowVisible($s)-and-not[VisualFrame]::IsZoomed($script:h)){throw 'An overlay is hidden'}}
 return @($ss|Where-Object{[VisualFrame]::GetProp($_,'Bevel95.Input')-ne[IntPtr]::Zero})[0]
}
function Button-Point([string]$Kind){
 $inputH=Overlay-Input;$rr=Rect-Of $script:h;$ir=Rect-Of $inputH
 $top=@([VisualFrame]::Overlays($script:h,$script:runner.Id)|Where-Object{[VisualFrame]::GetProp($_,'Bevel95.ButtonSize')-ne[IntPtr]::Zero})[0];$tr=Rect-Of $top
 $xy=[VisualFrame]::GetProp($top,("Bevel95.$Kind.XY")).ToInt64();$wh=[VisualFrame]::GetProp($top,("Bevel95.$Kind.WH")).ToInt64()
 if($wh-eq0){throw "Missing exact button geometry for $Kind"}
 $x=[int]($tr.L+($xy-shr16)+[Math]::Floor(($wh-shr16)/2));$y=[int]($tr.T+($xy-band65535)+[Math]::Floor(($wh-band65535)/2))
 return @{H=$inputH;X=$x-$ir.L;Y=$y-$ir.T;ScreenX=$x;ScreenY=$y}
}
function Post-Button([string]$kind,[uint32]$msg){$p=Button-Point $kind;[void][VisualFrame]::PostMessage($p.H,$msg,[UIntPtr]::new([uint64]1),[VisualFrame]::Packed($p.X,$p.Y));Start-Sleep -Milliseconds 100}
function Compare-Caption([string]$a,[string]$b){
 $top=@([VisualFrame]::Overlays($script:h,$script:runner.Id)|Where-Object{[VisualFrame]::GetProp($_,'Bevel95.ButtonSize')-ne[IntPtr]::Zero})[0];$r=Rect-Of $top
 # Compare the presentation crop only: invisible sizing margins can show a
 # system cursor or background window and are not part of the painted caption.
 $wr=Rect-Of $script:h
 return [VisualFrame]::CaptionDifference((Join-Path $out ($a+'.png')),(Join-Path $out ($b+'.png')),($r.L-$wr.L),($r.Right-$wr.L),($r.B-$r.T))
}
$old=[VisualFrame]::SetThreadDpiAwarenessContext([IntPtr](-4));$app=$null;$runner=$null;$mouseHeld=$false;$savedPointer=New-Object VisualFrame+P;[void][VisualFrame]::GetCursorPos([ref]$savedPointer)
try {
 if(Get-Process foreign_frame -ErrorAction SilentlyContinue){throw 'Another prototype is running'}
 $scratch=Join-Path $PSScriptRoot 'foreign-frame-scratch.ps1'
 if($Notepad){$app=Start-Process (Join-Path $env:WINDIR 'System32/notepad.exe') -PassThru}
 elseif($Charmap){$app=Start-Process (Join-Path $env:WINDIR 'System32/charmap.exe') -PassThru}
 else{$app=Start-Process powershell -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',$scratch) -PassThru -WindowStyle Hidden}
 $deadline=[DateTime]::UtcNow.AddSeconds(12);$h=[IntPtr]::Zero
 do{$app.Refresh();if($app.HasExited){throw 'Scratch exited'};$h=$app.MainWindowHandle;if($h-eq[IntPtr]::Zero){Start-Sleep -Milliseconds 100}}while($h-eq[IntPtr]::Zero-and[DateTime]::UtcNow-lt$deadline)
 if($h-eq[IntPtr]::Zero){throw 'No scratch window'}
 [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,760,460,0x40);[void][VisualFrame]::SetForegroundWindow($h)
 Save-State 'native-before'
 $arguments=if($All){@('--all','--seconds','90')}else{@('--pid',$app.Id,'--seconds','90')}
 $arguments+=@('--theme',$Theme)
 $runner=Start-Process $exe -ArgumentList $arguments -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $out 'stdout.txt') -RedirectStandardError (Join-Path $out 'stderr.txt');$runnerHandle=$runner.Handle
 Start-Sleep -Milliseconds 650;$runner.Refresh();if($runner.HasExited){throw 'Prototype exited'}
 $null=Overlay-Input;Save-State 'normal';Save-State 'normal-caption' -Caption
 $rr=Rect-Of $h;$point=New-Object VisualFrame+P;$point.X=$rr.L+75;$point.Y=$rr.T+20
 if([VisualFrame]::WindowFromPoint($point)-ne$h){throw 'Native drag caption intercepted'}
 $p=Button-Point $(if($Charmap){'Minimize'}else{'Maximize'});$point.X=$p.ScreenX;$point.Y=$p.ScreenY
 if([VisualFrame]::WindowFromPoint($point)-ne$p.H){throw 'Compact button input is not on top'}
 if($Physical){
  # Every physical button-down is guarded by a pick of this script's own surface.
  [void][VisualFrame]::SetCursorPos($p.ScreenX,$p.ScreenY);[VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 180
  Save-State 'physical-held' -Caption
  if((Compare-Caption 'normal-caption' 'physical-held')-lt8){throw 'Physical down has no pressed appearance'}
  $rr=Rect-Of $h;[void][VisualFrame]::SetCursorPos($rr.L+130,$rr.T+100);Start-Sleep -Milliseconds 180;Save-State 'physical-outside' -Caption
  [VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 180
  if([VisualFrame]::IsZoomed($h)){throw 'Physical release outside activated button'}
  $p=Button-Point $(if($Charmap){'Minimize'}else{'Maximize'});[void][VisualFrame]::SetCursorPos($p.ScreenX,$p.ScreenY);Start-Sleep -Milliseconds 80
  $point.X=$p.ScreenX;$point.Y=$p.ScreenY;if([VisualFrame]::WindowFromPoint($point)-ne$p.H){throw 'Physical pick changed'}
  [VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 100;[VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 450
  if($Charmap){if(-not[VisualFrame]::IsIconic($h)){throw 'Physical minimize failed'}}
  else{if(-not[VisualFrame]::IsZoomed($h)){throw 'Physical maximize failed'};Save-State 'physical-maximized' -Caption}
  [void][VisualFrame]::ShowWindow($h,9);Start-Sleep -Milliseconds 400
  # Exercise the genuine native move loop and shell left-edge Snap.
  if(-not$Charmap){
  $rr=Rect-Of $h;$point.X=$rr.L+90;$point.Y=$rr.T+20
  if([VisualFrame]::WindowFromPoint($point)-ne$h){throw 'Physical drag cannot reach native caption'}
  [void][VisualFrame]::SetCursorPos($point.X,$point.Y);[VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 100
  foreach($x in @(($point.X-20),160,100,40,2,0)){[void][VisualFrame]::SetCursorPos($x,220);Start-Sleep -Milliseconds 80}
  Save-State 'physical-snap-held' -Caption;[VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 600
  Save-State 'physical-snapped'
  $sr=Rect-Of $h;$work=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  if([Math]::Abs(($sr.Right-$sr.L)-($work.Width/2))-gt50-or[Math]::Abs($sr.L-$work.Left)-gt20){throw "Native left Snap geometry failed: $($sr.L),$($sr.T),$($sr.Right),$($sr.B)"}
  [void][VisualFrame]::ShowWindow($h,9);[void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,760,460,0x40);Start-Sleep -Milliseconds 350
  $rr=Rect-Of $h;$point.X=$rr.Right-2;$point.Y=$rr.B-2
  if([VisualFrame]::WindowFromPoint($point)-ne$h){throw 'Native sizing corner intercepted'}
  [void][VisualFrame]::SetCursorPos($point.X,$point.Y);[VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 100
  foreach($i in 0..18){[void][VisualFrame]::SetCursorPos(($point.X-9*$i),($point.Y-5*$i));Start-Sleep -Milliseconds 24
   foreach($surface in [VisualFrame]::Overlays($h,$runner.Id)){if(-not[VisualFrame]::IsWindowVisible($surface)){throw 'Surface hidden in native resize loop'}}
   if($i-in@(0,9,18)){Save-State ('physical-resize-'+$i) -Caption}
  }
  [VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 200
  $sized=Rect-Of $h;if(($sized.Right-$sized.L)-ge($rr.Right-$rr.L)-50){throw 'Real native resize did not change size'}
  Save-State 'physical-resized'
  }
  [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,760,460,0x40);Start-Sleep -Milliseconds 250
  # Drag from the blank area covering the former native Minimize region.
  $p=Button-Point 'Minimize';$ir=Rect-Of $p.H;$rr=Rect-Of $h
  $point.X=$ir.L+5;$point.Y=$p.ScreenY
  if($point.X-ge$p.ScreenX-15){throw 'No remnant button-area point for regression'}
  if([VisualFrame]::WindowFromPoint($point)-ne$p.H){throw 'Right caption does not use guarded input block'}
  [void][VisualFrame]::SetCursorPos($point.X,$point.Y);[VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 100
  foreach($i in 1..8){[void][VisualFrame]::SetCursorPos(($point.X+12*$i),($point.Y+4*$i));Start-Sleep -Milliseconds 35}
  [VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 250
  $moved=Rect-Of $h;if([Math]::Abs($moved.L-$rr.L)-lt60){throw 'Dragging right caption did not move target'}
  if([Math]::Abs(($moved.L-$rr.L)-96)-gt15-or[Math]::Abs(($moved.T-$rr.T)-32)-gt15){throw "Right caption drag jumped: $($moved.L-$rr.L),$($moved.T-$rr.T)"}
  if([VisualFrame]::IsIconic($h)-or[VisualFrame]::IsZoomed($h)){throw 'Right caption hit hidden native button'}
  Save-State 'right-caption-dragged'
  Write-Output "Right caption moved rect=$($moved.L),$($moved.T),$($moved.Right),$($moved.B)"
  if(-not$Charmap){
  $p=Button-Point 'Minimize';$ir=Rect-Of $p.H;$point.X=$ir.L+5;$point.Y=$p.ScreenY
  [void][VisualFrame]::SetCursorPos($point.X,$point.Y)
  foreach($click in 1..2){[VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 45;[VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 70}
  Start-Sleep -Milliseconds 400;if(-not[VisualFrame]::IsZoomed($h)){throw 'Right-caption double click failed'}
  Save-State 'right-caption-double-click-maximized' -Caption
  [void][VisualFrame]::ShowWindow($h,9);Start-Sleep -Milliseconds 350
  $p=Button-Point 'Minimize';$ir=Rect-Of $p.H;$point.X=$ir.L+5;$point.Y=$p.ScreenY
  [void][VisualFrame]::SetCursorPos($point.X,$point.Y);[VisualFrame]::Mouse(2);$mouseHeld=$true;Start-Sleep -Milliseconds 100
  foreach($x in @(($point.X-20),400,200,80,10,0)){[void][VisualFrame]::SetCursorPos($x,250);Start-Sleep -Milliseconds 80}
  [VisualFrame]::Mouse(4);$mouseHeld=$false;Start-Sleep -Milliseconds 700
  Save-State 'right-caption-snapped';$sr=Rect-Of $h
  if([Math]::Abs(($sr.Right-$sr.L)-($work.Width/2))-gt50-or[Math]::Abs($sr.L-$work.Left)-gt20){throw 'Snap from right caption failed'}
  }
  [void][VisualFrame]::ShowWindow($h,9);[void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,760,460,0x40);Start-Sleep -Milliseconds 250
  Save-State 'normal-caption' -Caption
 }
 $testedButton=if($Charmap){'Minimize'}else{'Maximize'}
 Post-Button $testedButton 0x201;Save-State 'pressed' -Caption
 if((Compare-Caption 'normal-caption' 'pressed')-lt8){throw 'No pressed animation in real screenshot'}
 $p=Button-Point $testedButton;[void][VisualFrame]::PostMessage($p.H,0x200,[UIntPtr]::new([uint64]1),[VisualFrame]::Packed(-10,60));Start-Sleep -Milliseconds 100;Save-State 'cancelled-drag-out' -Caption
 [void][VisualFrame]::PostMessage($p.H,0x202,[UIntPtr]::Zero,[VisualFrame]::Packed(-10,60));Start-Sleep -Milliseconds 100
 if([VisualFrame]::IsZoomed($h)){throw 'Releasing outside triggered maximize'}
 if((Compare-Caption 'normal-caption' 'cancelled-drag-out')-ne0){throw 'Cancelled button remains pressed'}
 if(-not$Charmap){
 [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,180,340,0x40);Start-Sleep -Milliseconds 250;Save-State 'narrow'
 [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,760,460,0x40);Start-Sleep -Milliseconds 250
 Post-Button 'Maximize' 0x201;Post-Button 'Maximize' 0x202;Start-Sleep -Milliseconds 450
 if(-not[VisualFrame]::IsZoomed($h)){throw 'Compact maximize did not work'}
 Save-State 'maximized' -Caption
 Post-Button 'Maximize' 0x201;Save-State 'maximized-pressed' -Caption;Post-Button 'Maximize' 0x202;Start-Sleep -Milliseconds 450
 if([VisualFrame]::IsZoomed($h)){throw 'Compact restore did not work'}
 }
 Save-State 'restored' -Caption
 $visibleSamples=0;$hiddenSamples=0
 foreach($i in 0..44){$w=370+($i*23)%430;$height=230+($i*37)%310;[void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,$w,$height,0x40);Start-Sleep -Milliseconds 18
  foreach($s in [VisualFrame]::Overlays($h,$runner.Id)){if([VisualFrame]::IsWindowVisible($s)){$visibleSamples++}else{$hiddenSamples++}}
  if($i-in@(0,11,22,33,44)){Save-State ('resize-'+$i) -Caption}
 }
 if($hiddenSamples-ne0){throw "Hidden surfaces during resize: $hiddenSamples"}
 [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),120,110,760,460,0x40);Start-Sleep -Milliseconds 200
 Post-Button 'Minimize' 0x201;Save-State 'minimize-pressed' -Caption;Post-Button 'Minimize' 0x202;Start-Sleep -Milliseconds 350
 if(-not[VisualFrame]::IsIconic($h)){throw 'Compact minimize did not work'}
 foreach($s in [VisualFrame]::Overlays($h,$runner.Id)){if([VisualFrame]::IsWindowVisible($s)){throw 'Overlay remained while minimized'}}
 [void][VisualFrame]::ShowWindow($h,9);[void][VisualFrame]::SetForegroundWindow($h);Start-Sleep -Milliseconds 350
 Save-State 'after-minimize-restore'
 Post-Button 'Close' 0x201;Save-State 'close-pressed' -Caption;Post-Button 'Close' 0x202;Start-Sleep -Milliseconds 300
 if([VisualFrame]::IsWindow($h)){throw 'Compact close did not work'}
 if($All){$control=[VisualFrame]::Control($runner.Id);[void][VisualFrame]::PostMessage($control,0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero)}
 if(-not$runner.WaitForExit(5000)-or$runner.ExitCode-ne0){throw 'Prototype shutdown failed'}
 $errors=Get-Content (Join-Path $out 'stderr.txt') -Raw;if($errors){throw $errors}
 Write-Output "PASS visual: pressed/cancelled pixels, native caption and button picks, right-caption drag without jumps, enabled caption commands; visible resize samples=$visibleSamples hidden=$hiddenSamples fixed=$Charmap"
} finally {
 if($mouseHeld){[VisualFrame]::Mouse(4)}
 if($Physical){[void][VisualFrame]::SetCursorPos($savedPointer.X,$savedPointer.Y)}
 if($runner){$runner.Refresh();if(-not$runner.HasExited){$control=[VisualFrame]::Control($runner.Id);[void][VisualFrame]::PostMessage($control,0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero);if(-not$runner.WaitForExit(3000)){$runner.Kill();$runner.WaitForExit()}}}
 if($app){$app.Refresh();if(-not$app.HasExited){[void]$app.CloseMainWindow();if(-not$app.WaitForExit(3000)){$app.Kill();$app.WaitForExit()}}}
 [void][VisualFrame]::SetThreadDpiAwarenessContext($old)
}
