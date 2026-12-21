# Record only a new scratch window; crop the desktop to the test area.
param([string]$Label='before',[switch]$Existing,[string]$Theme='win98',[switch]$Profile)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
# Reuse the native input/capture declarations, without running the visual suite.
$source=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'foreign-frame-visual-smoke.ps1'))
$declarations=$source.Substring($source.IndexOf('Add-Type -AssemblyName'),$source.IndexOf('$old=')-$source.IndexOf('Add-Type -AssemblyName'))
Invoke-Expression $declarations
$out=Join-Path $root ('target/foreign-frame-resize-video/'+$Label)
New-Item -ItemType Directory -Force $out|Out-Null
$old=[VisualFrame]::SetThreadDpiAwarenessContext([IntPtr](-4));$saved=New-Object VisualFrame+P;[void][VisualFrame]::GetCursorPos([ref]$saved)
$app=$null;$runner=$null;$rec=$null;$owns=$false;$samples=[Collections.Generic.List[string]]::new();$samples.Add('speed,ms,x,y,caption_height,button_width,button_height')
function Drag-Corner([int]$dx,[int]$dy,[int]$duration,[string]$speed){
 $r=Rect-Of $script:h;$point=New-Object VisualFrame+P;$point.X=$r.L+1;$point.Y=$r.T+1
 if([VisualFrame]::WindowFromPoint($point)-ne$script:h){throw 'Own native sizing corner is not reachable'}
 [void][VisualFrame]::SetCursorPos($point.X,$point.Y);[VisualFrame]::Mouse(2)
 try{$clock=[Diagnostics.Stopwatch]::StartNew();while($clock.ElapsedMilliseconds-lt$duration){
  $f=[Math]::Min(1,$clock.ElapsedMilliseconds/[double]$duration);[void][VisualFrame]::SetCursorPos(($point.X+[int]($f*$dx)),($point.Y+[int]($f*$dy)))
  $r=Rect-Of $script:h;$c=Rect-Of $script:caption;$b=[VisualFrame]::GetProp($script:caption,'Bevel95.ButtonSize').ToInt64()
  $samples.Add(($speed+','+$clock.ElapsedMilliseconds+','+$r.L+','+$r.T+','+($c.B-$c.T)+','+($b-shr16)+','+($b-band65535)))
  Start-Sleep -Milliseconds 12
 };[void][VisualFrame]::SetCursorPos(($point.X+$dx),($point.Y+$dy));Start-Sleep -Milliseconds 60}finally{[VisualFrame]::Mouse(4)}
}
try{
 if($Existing){$runner=Get-Process foreign_frame -ErrorAction Stop|Select-Object -First 1}
 elseif(Get-Process foreign_frame -ErrorAction SilentlyContinue){throw 'Existing prototype must be stopped'}
 $app=Start-Process powershell -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'foreign-frame-scratch.ps1')) -PassThru -WindowStyle Hidden
 $deadline=[DateTime]::UtcNow.AddSeconds(12);$h=[IntPtr]::Zero
 do{$app.Refresh();$h=$app.MainWindowHandle;if($h-eq[IntPtr]::Zero){Start-Sleep -Milliseconds 100}}while($h-eq[IntPtr]::Zero-and[DateTime]::UtcNow-lt$deadline)
 if($h-eq[IntPtr]::Zero){throw 'No scratch window'}
 [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),240,180,850,540,0x40)
 if(-not$Existing){$exe=Join-Path $root 'target/x86_64-pc-windows-gnu/debug/examples/foreign_frame.exe';$arguments=@('--pid',$app.Id,'--theme',$Theme,'--seconds','90');if($Profile){$arguments+='--profile'};$runner=Start-Process $exe -ArgumentList $arguments -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $out 'stdout.txt') -RedirectStandardError (Join-Path $out 'stderr.txt');$keep=$runner.Handle;$owns=$true}
 Start-Sleep -Milliseconds 650
 $caption=@([VisualFrame]::Overlays($h,$runner.Id)|Where-Object{[VisualFrame]::GetProp($_,'Bevel95.ButtonSize')-ne[IntPtr]::Zero})[0]
 if(-not$caption){throw 'No caption'}
 $psi=[Diagnostics.ProcessStartInfo]::new((Get-Command ffmpeg).Source);$psi.UseShellExecute=$false;$psi.CreateNoWindow=$true;$psi.RedirectStandardInput=$true;$psi.RedirectStandardError=$true
 $psi.Arguments='-hide_banner -y -f gdigrab -framerate 60 -draw_mouse 1 -offset_x 100 -offset_y 60 -video_size 1040x720 -i desktop -an -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p '+[char]34+(Join-Path $out 'top-left-resize.mp4')+[char]34
 $rec=[Diagnostics.Process]::Start($psi);$errors=$rec.StandardError.ReadToEndAsync();Start-Sleep -Milliseconds 650
 foreach($pair in @(@('slow',2400),@('medium',850),@('fast',160),@('fast-repeat',100))){
  Drag-Corner -100 -75 $pair[1] ($pair[0]+'-out');Start-Sleep -Milliseconds 180
  Drag-Corner 180 130 $pair[1] ($pair[0]+'-in');Start-Sleep -Milliseconds 180
  Drag-Corner -80 -55 $pair[1] ($pair[0]+'-back');Start-Sleep -Milliseconds 220
 }
 Start-Sleep -Milliseconds 400;$rec.StandardInput.WriteLine('q');if(-not$rec.WaitForExit(10000)){throw 'FFmpeg did not stop'}
 $errors.Result|Set-Content (Join-Path $out 'ffmpeg.log');if($rec.ExitCode-ne0){throw 'FFmpeg failed'};$rec=$null
 $samples|Set-Content (Join-Path $out 'geometry.csv');$data=Import-Csv (Join-Path $out 'geometry.csv')
 Write-Output ('Button sizes: '+(($data|ForEach-Object{$_.button_width+'x'+$_.button_height}|Sort-Object -Unique)-join', '))
 Write-Output ('Caption heights: '+(($data.caption_height|Sort-Object -Unique)-join', '))
 & (Get-Command ffprobe).Source -v error -show_entries stream=width,height,nb_frames,r_frame_rate -show_entries format=duration -of json (Join-Path $out 'top-left-resize.mp4')
}finally{
 [VisualFrame]::Mouse(4);[void][VisualFrame]::SetCursorPos($saved.X,$saved.Y)
 if($rec-and-not$rec.HasExited){try{$rec.StandardInput.WriteLine('q');[void]$rec.WaitForExit(3000)}catch{};if(-not$rec.HasExited){$rec.Kill()}}
 if($owns-and$runner){$runner.Refresh();if(-not$runner.HasExited){[void][VisualFrame]::PostMessage([VisualFrame]::Control($runner.Id),0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero);if(-not$runner.WaitForExit(4000)){$runner.Kill()}}}
 if($app){$app.Refresh();if(-not$app.HasExited){[void]$app.CloseMainWindow();if(-not$app.WaitForExit(3000)){$app.Kill()}}}
 [void][VisualFrame]::SetThreadDpiAwarenessContext($old)
}
