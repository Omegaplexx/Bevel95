# Changes only its own temporary settings file, never the real Bevel95 settings.
$ErrorActionPreference='Stop'
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$source=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'foreign-frame-visual-smoke.ps1'))
Invoke-Expression $source.Substring($source.IndexOf('Add-Type -AssemblyName'),$source.IndexOf('$old=')-$source.IndexOf('Add-Type -AssemblyName'))
$out=Join-Path $root 'target/foreign-frame-theme-smoke';New-Item -ItemType Directory -Force $out|Out-Null
$settings=Join-Path $out 'settings.txt';$utf8=[Text.UTF8Encoding]::new($false)
$old=[VisualFrame]::SetThreadDpiAwarenessContext([IntPtr](-4));$runner=$null;$app=$null
try{
 if(Get-Process foreign_frame -ErrorAction SilentlyContinue){throw 'Existing prototype must be stopped'}
 [IO.File]::WriteAllText($settings,"era = win98`nscale = 1.25`nbar_style = classic`n",$utf8)
 $app=Start-Process powershell -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'foreign-frame-scratch.ps1')) -PassThru -WindowStyle Hidden
 $deadline=[DateTime]::UtcNow.AddSeconds(12);$h=[IntPtr]::Zero
 do{$app.Refresh();$h=$app.MainWindowHandle;if($h-eq[IntPtr]::Zero){Start-Sleep -Milliseconds 100}}while($h-eq[IntPtr]::Zero-and[DateTime]::UtcNow-lt$deadline)
 if($h-eq[IntPtr]::Zero){throw 'No scratch window'}
 [void][VisualFrame]::SetWindowPos($h,[IntPtr](-1),180,100,760,460,0x40)
 $exe=Join-Path $root 'target/x86_64-pc-windows-gnu/debug/examples/foreign_frame.exe'
 $runner=Start-Process $exe -ArgumentList @('--pid',$app.Id,'--settings',$settings,'--seconds','40') -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $out 'stdout.txt') -RedirectStandardError (Join-Path $out 'stderr.txt');$keep=$runner.Handle
 Start-Sleep -Milliseconds 700
 $top=@([VisualFrame]::Overlays($h,$runner.Id)|Where-Object{[VisualFrame]::GetProp($_,'Bevel95.ButtonSize')-ne[IntPtr]::Zero})[0]
 if(-not$top){throw 'No caption'}
 $cases=@(@('win98','era = win98','bar_style = classic'),@('win7-basic','era = win98','bar_style = 7'),@('win95','era = win95','bar_style = classic'),@('win7-again','era = win98','bar_style = 7'))
 $results=@()
 foreach($case in $cases){
  [IO.File]::WriteAllText($settings,($case[1]+"`n"+$case[2]+"`nscale = 1.25`nscale_7 = 1.25`n"),$utf8);Start-Sleep -Milliseconds 600
  [VisualFrame]::Save($h,(Join-Path $out ($case[0]+'.png')),$false)
  $size=[VisualFrame]::GetProp($top,'Bevel95.ButtonSize').ToInt64();$width=$size-shr16;$height=$size-band65535
  if($case[0]-like'win7*'){if($width-ne39-or$height-ne22){throw "Unexpected Windows 7 control $width x $height"}}else{if($width-ne20-or$height-ne18){throw "Unexpected classic control $width x $height"}}
  $results+="$($case[0]): ${width}x${height}; same target and caption HWND"
 }
 [IO.File]::WriteAllText($settings,'',$utf8);Start-Sleep -Milliseconds 400
 $now=[VisualFrame]::GetProp($top,'Bevel95.ButtonSize').ToInt64();if($now-ne$size){throw 'Empty settings reset the look'}
 [void][VisualFrame]::ShowWindow($h,3);Start-Sleep -Milliseconds 500;[VisualFrame]::Save($h,(Join-Path $out 'win7-maximized.png'),$true)
 $r=Rect-Of $top;if($r.T-ne[Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Top){throw 'Maximized caption starts outside visible work area'}
 $results+='Maximized caption starts at work-area top; empty settings preserve last look';$results|Set-Content (Join-Path $out 'results.txt');$results
 $errors=Get-Content (Join-Path $out 'stderr.txt') -Raw;if($errors){throw $errors}
}finally{
 if($runner){$runner.Refresh();if(-not$runner.HasExited){[void][VisualFrame]::PostMessage([VisualFrame]::Control($runner.Id),0x312,[UIntPtr]::new([uint64]1),[IntPtr]::Zero);if(-not$runner.WaitForExit(4000)){$runner.Kill()}}}
 if($app){$app.Refresh();if(-not$app.HasExited){[void]$app.CloseMainWindow();if(-not$app.WaitForExit(3000)){$app.Kill()}}}
 [void][VisualFrame]::SetThreadDpiAwarenessContext($old)
}
