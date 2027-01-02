# Uses the program as a person would, for real: it deletes, closes, uninstalls and changes Windows.
# Only for the throwaway machines of GitHub.
param($exe, $older, $before)
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This changes the computer. It only runs on GitHub.' }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class N {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c,string t);
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int c,bool r);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,int x,int y,int d,IntPtr e);
 [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int s);
 [DllImport("user32.dll")] public static extern void keybd_event(byte k,byte s,uint f,IntPtr e);
}
'@
$A = [System.Windows.Automation.AutomationElement]
$out = "$PWD\shots"; New-Item -ItemType Directory -Force $out | Out-Null
$script:bad = @(); $script:p = $null

function All($h) { $A::FromHandle($h).FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition) }
function Names($h) { (All $h | % { ($_.Current.Name + ' ' + $_.Current.HelpText).Trim() } | ? { $_ }) -join ' | ' }
function Until($what, $test, $s = 15) { $end = (Get-Date).AddSeconds($s); do { if (& $test) { return }; Start-Sleep -Milliseconds 200 } while ((Get-Date) -lt $end); throw "never happened: $what" }
function Find($h, $like, $s = 15) {
  $end = (Get-Date).AddSeconds($s)
  do { foreach ($e in All $h) { if ($e.Current.Name -like $like -and $e.Current.IsKeyboardFocusable -and $e.Current.IsEnabled) { return $e } }; Start-Sleep -Milliseconds 200 } while ((Get-Date) -lt $end)
  throw "not found: $like"
}
function Press($h, $like, $s = 15) {
  $e = Find $h $like $s; $o = $null
  foreach ($k in [System.Windows.Automation.InvokePattern], [System.Windows.Automation.TogglePattern], [System.Windows.Automation.SelectionItemPattern], [System.Windows.Automation.ExpandCollapsePattern]) {
    if ($e.TryGetCurrentPattern($k::Pattern, [ref]$o)) {
      switch ($k.Name) { InvokePattern { $o.Invoke() } TogglePattern { $o.Toggle() } SelectionItemPattern { $o.Select() } ExpandCollapsePattern { $o.Expand() } }
      Start-Sleep -Milliseconds 500; return
    }
  }
  throw "cannot be pressed: $like"
}
function Screen($name) {
  $r = [Windows.Forms.SystemInformation]::VirtualScreen; $b = New-Object Drawing.Bitmap $r.Width, $r.Height
  try { [Drawing.Graphics]::FromImage($b).CopyFromScreen($r.X, $r.Y, 0, 0, $b.Size); $b.Save("$out\$name.png") } catch { "no picture: $_" }
}
function Open($page, $kind = '--panel') {
  if ($script:p -and -not $script:p.HasExited) { [void]$script:p.CloseMainWindow(); [void]$script:p.WaitForExit(5000) }
  $script:p = Start-Process $exe -ArgumentList $kind, $page -PassThru; [void]$script:p.Handle
  Until 'a window' { $script:p.Refresh(); $script:p.MainWindowHandle -ne 0 }
  Start-Sleep -Milliseconds 800; $script:p.MainWindowHandle
}
function State {
  if (-not $script:p) { return }
  if ($script:p.HasExited) { "      it ended with code $($script:p.ExitCode)" }
  elseif ($script:p.MainWindowHandle -eq 0) { "      no window; running: " + ((Get-Process | ? { $_.Path -eq $exe } | % { "$($_.Id) $($_.MainWindowTitle)" }) -join ', ') }
  else { "      " + (Names $script:p.MainWindowHandle) }
  Get-Content "$env:LOCALAPPDATA\RustyManager\errors.log" -Tail 5 -ErrorAction SilentlyContinue | % { "      log: $_" }
}
function Try-It($name, $do) {
  try { & $do; "ok    $name" }
  catch { $script:bad += $name; "FAIL  $name - $_"; State }
  Screen ($name -replace '\W+', '-')
}
function Old($path, $size = 100000) {
  New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
  [IO.File]::WriteAllBytes($path, (New-Object byte[] $size)); $i = Get-Item $path; $i.CreationTime = $i.LastWriteTime = (Get-Date).AddDays(-60)
}
function Reg($key, $name) { (Get-ItemProperty $key -ErrorAction SilentlyContinue).$name }
function In-Bin($like) { [bool]((New-Object -ComObject Shell.Application).Namespace(10).Items() | ? { $_.Name -like $like }) }
function Key([byte[]]$keys) { foreach ($k in $keys) { [N]::keybd_event($k, 0, 0, 0) }; [array]::Reverse($keys); foreach ($k in $keys) { [N]::keybd_event($k, 0, 2, 0) } }
function Drag($x, $y, $x2, $y2) {
  [void][N]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 150; [N]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 100
  1..10 | % { [void][N]::SetCursorPos($x + ($x2 - $x) * $_ / 10, $y + ($y2 - $y) * $_ / 10); Start-Sleep -Milliseconds 30 }
  [N]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 400
}
function Wait-Window($class, $s = 10) { $script:w = [IntPtr]::Zero; Until $class { $script:w = [N]::FindWindowW($class, [NullString]::Value); $script:w -ne [IntPtr]::Zero } $s; $script:w }

# The ARM machines start with Windows' first questions about privacy, the Start menu and WSL over everything, which take the mouse.
Get-Process WWAHost, UserOOBEBroker, CloudExperienceHost*, StartMenuExperienceHost, wsl -ErrorAction SilentlyContinue | % { "closed before starting: $($_.Name)"; $_ | Stop-Process -Force }
Start-Sleep 3; Screen 'before'; "windows open: " + ((Get-Process | ? { $_.MainWindowHandle -ne 0 } | % { $_.Name }) -join ', ')
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$run = 'Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved'
# An app of nobody: a window, or with "ad" a pop-up next to the clock a while after starting, without taking the focus.
function Sample($name) {
  $file = "$PWD\sample\$name.exe"; New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null
  Add-Type -OutputType WindowsApplication -OutputAssembly $file -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @"
using System; using System.Drawing; using System.Windows.Forms;
[assembly: System.Reflection.AssemblyTitle("$name")] [assembly: System.Reflection.AssemblyProduct("$name")]
class Ad : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  // On top like this, as TopMost takes the focus.
  protected override CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 8; return c; } } }
static class P { [STAThread] static void Main(string[] a) {
  Form f = a.Length > 0 ? new Ad() : new Form(); f.Text = "$name window";
  if (a.Length > 0) { var w = Screen.PrimaryScreen.WorkingArea; f.FormBorderStyle = FormBorderStyle.FixedToolWindow; f.ShowInTaskbar = false; f.StartPosition = FormStartPosition.Manual; f.Size = new Size(300, 200); f.Location = new Point(w.Right - 310, w.Bottom - 210); }
  if (a.Length == 0) { Application.Run(f); return; }
  f.FormClosed += delegate { Application.Exit(); };
  var t = new Timer { Interval = 1500, Enabled = true }; t.Tick += delegate { t.Stop(); f.Show(); }; Application.Run(); } }
"@
  $file
}
$app = Sample 'RM App'; $mine = Sample 'RM Mine'; $everyone = Sample 'RM Everyone'

Try-It 'deep cleanup, also as administrator' {
  $old = "$env:LOCALAPPDATA\Temp\rm-old.tmp"; $fresh = "$env:LOCALAPPDATA\Temp\rm-new.tmp"; $windows = "$env:SystemRoot\Temp\rm-old.tmp"
  Old $old; Old $windows; 'x' | Set-Content $fresh
  $h = Open cleanup; Press $h 'Tick all*' 60; Press $h 'Delete *'; if (-not (Test-Path $old)) { throw 'deleted before confirming' }
  Press $h 'Delete'; Until 'the old files go' { -not (Test-Path $old) -and -not (Test-Path $windows) } 90
  if (-not (Test-Path $fresh)) { throw 'a new file was deleted' }
}
Try-It 'boost' {
  $old = "$env:LOCALAPPDATA\Temp\rm-boost.tmp"; Old $old
  $h = Open home; Press $h 'Boost*'; if (-not (Test-Path $old)) { throw 'the first time it has to explain itself' }
  Press $h 'Boost'; Until 'the old file goes' { -not (Test-Path $old) } 30; Until 'it says so' { (Names $h) -like '*Memory given back*' }
}
Try-It 'health check' {
  $old = "$env:LOCALAPPDATA\Temp\rm-health.tmp"; Old $old
  $h = Open health; Press $h 'Carry on*' 60; if (-not (Test-Path $old)) { throw 'deleted before confirming' }
  Press $h 'Carry on'; Until 'the old file goes' { -not (Test-Path $old) } 30; Until 'it says so' { (Names $h) -like '*Freed*' }
}
Try-It 'to the Recycle Bin' {
  Old "$HOME\Downloads\rm-sample.zip" 3000000
  $h = Open downloads '--files'; Press $h '*rm-sample.zip*'; Press $h 'Move to the Recycle Bin*'; Press $h 'Move*'
  Until 'it leaves' { -not (Test-Path "$HOME\Downloads\rm-sample.zip") }; Until 'it is in the bin' { In-Bin 'rm-sample*' }
}
Try-It 'emptying the bin' {
  $h = Open cleanup; Press $h 'Recycle Bin' 60; Press $h 'Delete *'; Press $h 'Delete'; Until 'the bin is empty' { -not (In-Bin 'rm-sample*') } 30
}
Try-It 'closing an app' {
  $n = Start-Process $app -PassThru; Until 'its window' { $n.Refresh(); $n.MainWindowHandle -ne 0 }
  $h = Open processes; Press $h 'RM App: Close' 20; Press $h 'Close'; if (-not $n.WaitForExit(8000)) { throw 'still open' }
}
Try-It 'an app on another virtual desktop' {
  $n = Start-Process $app -PassThru; Until 'its window' { $n.Refresh(); $n.MainWindowHandle -ne 0 }; $there = $n.MainWindowHandle
  Key 0x11, 0x5B, 0x44
  try {
    Until 'it is left behind' { $v = 0; [void][N]::DwmGetWindowAttribute($there, 14, [ref]$v, 4); $v -eq 2 }
    $h = Open processes; Press $h 'RM App: Close' 20; Press $h 'Close'; if (-not $n.WaitForExit(8000)) { throw 'still open' }
  } finally { if (-not $n.HasExited) { $n.Kill() }; Key 0x11, 0x5B, 0x73; Start-Sleep 1 }
}
Try-It 'startup apps, mine and of everyone' {
  Set-ItemProperty "HKCU:\$run" 'RM Mine' $mine; Set-ItemProperty "HKLM:\$run" 'RM Everyone' $everyone
  $h = Open startup
  foreach ($x in @('RM Mine', 'HKCU:', $mine), @('RM Everyone', 'HKLM:', $everyone)) {
    $off = { $v = Reg "$($x[1])\$approved\Run" $x[0]; $v -and ($v[0] -band 1) }
    Press $h "$($x[0])*"; Until "$($x[0]) off" $off; Press $h "$($x[0])*"; Until "$($x[0]) on" { -not (& $off) }
    if ((Reg "$($x[1])\$run" $x[0]) -ne $x[2]) { throw 'the entry changed' }
  }
}
Try-It 'uninstalling, and what it leaves' {
  $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\RMSample'; $dir = "$env:LOCALAPPDATA\Programs\RMSample"; $left = "$env:APPDATA\RMSample"
  New-Item -ItemType Directory -Force $dir, $left | Out-Null; 'x' | Set-Content "$left\a.txt"; Copy-Item $app "$dir\RMSample.exe"
  "@reg delete HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RMSample /f`r`n@del `"$dir\RMSample.exe`"" | Set-Content "$dir\uninstall.cmd"
  New-Item -Force $key | Out-Null
  foreach ($v in @('DisplayName', 'RMSample'), @('Publisher', 'RMSample'), @('InstallLocation', $dir), @('UninstallString', "`"$dir\uninstall.cmd`"")) { Set-ItemProperty $key $v[0] $v[1] }
  $h = Open uninstall; Press $h 'RMSample*Uninstall'; Press $h 'Uninstall'; Until 'its entry goes' { -not (Test-Path $key) } 30
  Press $h "*$dir" 40; Press $h "*$left"; Press $h 'Move to the Recycle Bin'; Press $h 'Remove'; Until 'what it left goes' { -not (Test-Path $left) } 30
}
Try-It 'the taskbar and back' {
  $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; Set-ItemProperty $k TaskbarAl 0 -Type DWord
  $h = Open restore; Press $h 'Alignment*Put back'; Press $h 'Put back'; Until 'centered' { $v = Reg $k TaskbarAl; $null -eq $v -or $v -eq 1 }
  Press $h 'Undo'; Press $h 'Undo' 2; Until 'as before' { (Reg $k TaskbarAl) -eq 0 }
}
Try-It 'network' {
  $h = Open network; Press $h '*Clear'; Until 'the cache is cleared' { (Names $h) -like '*Cleared.*' }
  Press $h '*Check'; Until 'the connection is checked' { (Names $h) -like '*Internet*Fine.*' } 40
  Press $h '*Start'; Until 'the speed' { (Names $h) -match '\d Mbps' -and (Names $h) -like '*Latency*' } 60; Start-Sleep 20
  "      " + ((Names $h) -split ' \| ' | ? { $_ -match 'Mbps|ms$' } | Select-Object -Unique)
}
Try-It 'start with Windows' {
  $h = Open settings; Press $h 'Start with Windows*'; Until 'its entry' { (Reg "HKCU:\$run" 'RustyManager') -like '*--tray*' }
  Press $h 'Start with Windows*'; Until 'no entry' { -not (Reg "HKCU:\$run" 'RustyManager') }
}
Try-It 'looking for a new version' { $h = Open settings; Press $h 'RustyManager*Check'; Until 'an answer' { (Names $h) -match 'latest version|is out' } 20 }
Try-It 'a capture from the keyboard, copied' {
  $h = Open tools; Press $h 'Options'; Press $h '*Ctrl + Alt + C*'; Start-Sleep 1; Set-Clipboard 'before'
  Key 0x11, 0x12, 0x43; [void](Wait-Window 'RustyManager.Overlay'); Start-Sleep -Milliseconds 500; Drag 200 200 500 400
  $f = Wait-Window 'RustyManager.Float'; Press $f 'Copy the picture'; Until 'a picture in the clipboard' { [Windows.Forms.Clipboard]::ContainsImage() }
  $i = [Windows.Forms.Clipboard]::GetImage(); "      $($i.Width) x $($i.Height)"
}
Try-It 'tools for the text selected' {
  $o = [N]::FindWindowW('RustyManager.Overlay', [NullString]::Value); if ($o -ne [IntPtr]::Zero) { [void][N]::PostMessageW($o, 0x10, 0, 0) }
  $h = Open tools; Press $h 'Options'; Press $h '*selected*'; Start-Sleep 1; [void]$script:p.CloseMainWindow()
  'sample words to select' | Set-Content "$env:TEMP\words.txt"; Start-Process notepad "$env:TEMP\words.txt"
  # The one of Windows 11 opens from another process, slowly the first time, and has its text further in.
  Until 'Notepad' { $script:form = Get-Process notepad -ErrorAction SilentlyContinue | ? { $_.MainWindowHandle -ne 0 } | Select-Object -First 1; $script:form } 60; $left, $line = if ($form.Path -like '*WindowsApps*') { 118, 200 } else { 112, 160 }
  [void][N]::MoveWindow($form.MainWindowHandle, 100, 100, 600, 400, $true); Start-Sleep 1; Set-Clipboard 'before'
  "      ours: " + ((Get-CimInstance Win32_Process | ? { $_.ExecutablePath -eq $exe } | % { $_.CommandLine -replace '^"[^"]*" ' }) -join ', ')
  Drag $left $line 400 $line; Screen 'selecting'
  $f = Wait-Window 'RustyManager.Float'; Press $f 'Copy'; Until 'the text in the clipboard' { (Get-Clipboard) -like 'sample*' }; "      $(Get-Clipboard)"; $form.Kill()
}
# Everything here is an administrator's, and those windows are never touched. Closing one was tried by hand.
Try-It 'leaving alone the pop-up of an administrator' {
  $h = Open popups; Press $h 'Close pop-ups*'; Start-Sleep 1
  $ad = Start-Process $app 'ad' -PassThru; Start-Sleep 5; if ($ad.HasExited) { throw 'it was closed' }; $ad.Kill()
  $h = Open popups; if ((Names $h) -notlike '*Nothing has been seen yet*') { throw 'it was noted' }
}
if (Test-Path $older) {
  Try-It 'telling of a new version, and installing it' {
    Get-Process | ? { $_.Path -eq $exe } | % { $_.Kill() }; Start-Sleep 1
    # These machines are in Do not disturb, which throws notifications away. Its button has the focus in the notification center.
    Key 0x5B, 0x4E; Start-Sleep 3; Key 0x20; Start-Sleep 1; Screen 'do-not-disturb'; Key 0x1B; Start-Sleep 1
    $script:exe = $older; [void](Start-Process $older -ArgumentList '--tray' -PassThru); Start-Sleep 4; Screen 'notified'
    Key 0x5B, 0x4E; Start-Sleep 3; Screen 'notification-center'
    Key 0x1B; Start-Sleep 1
    $h = Open home; Until 'the card in Home' { (Names $h) -like '*There is a new version*' }; Screen 'card-in-Home'
    Press $h 'RustyManager*'; Press $h 'RustyManager*Update' 30
    Until 'the new one in its place' { (Get-Item $older).VersionInfo.ProductVersion -notlike '0.0.1*' } 60
    Until 'the new one is open' { $script:p = Get-Process | ? { $_.Path -eq $older -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1; $script:p } 20
    Start-Sleep 2; "      now $((Get-Item $older).VersionInfo.ProductVersion), " + ((Names $script:p.MainWindowHandle) -split ' \| ' | ? { $_ -like 'RustyManager*' } | Select-Object -First 2)
  }
}
if (Test-Path $before) {
  Try-It 'the version before, updating itself' {
    Get-Process | ? { $_.Path -eq $exe } | % { $_.Kill() }; Start-Sleep 1
    $script:exe = $before; $was = (Get-Item $before).VersionInfo.ProductVersion
    $h = Open settings; Press $h 'RustyManager*Update' 30 # since 0.3.0 it asks by itself
    Until 'the new one in its place' { (Get-Item $before).VersionInfo.ProductVersion -ne $was } 60
    Until 'the new one is open' { $script:p = Get-Process | ? { $_.Path -eq $before -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1; $script:p } 20
    "      from $was to $((Get-Item $before).VersionInfo.ProductVersion), $((Get-FileHash $before).Hash)"
  }
}
$left = Get-ChildItem $env:LOCALAPPDATA\RustyManager -Recurse -File -ErrorAction SilentlyContinue
"files: " + ($left.Name -join ', '); Get-Content "$env:LOCALAPPDATA\RustyManager\errors.log" -ErrorAction SilentlyContinue
Get-Process | ? { $_.Path -eq $exe } | % { $_.Kill() }
if ($bad) { "::error::Failed: $($bad -join '; ')"; exit 1 }
