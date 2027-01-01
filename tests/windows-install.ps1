# Installs the finished program the way a person would, uses it, and removes it.
$ErrorActionPreference = 'Stop'
# Waits for one program only (Start-Process -Wait also waits for everything it started).
function Run($file, $what) { $x = Start-Process $file -ArgumentList '/S' -PassThru; if (-not $x.WaitForExit(120000)) { Shot 'stuck'; throw "$what does not finish" }; "$what finished" }
function Shot($n) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $m = New-Object Drawing.Bitmap $b.Width, $b.Height; [Drawing.Graphics]::FromImage($m).CopyFromScreen(0, 0, 0, 0, $m.Size); $m.Save("$pwd\out\$n.png")
}
try {
New-Item -ItemType Directory -Force out | Out-Null
$setup = (Get-ChildItem target/release/bundle/nsis/*.exe)[0].FullName
"Installer: {0:N1} MB" -f ((Get-Item $setup).Length / 1MB)
Run $setup 'Installing'
$exe = "$env:ProgramFiles\Filezy\Filezy.exe"
if (-not (Test-Path $exe)) { throw 'not installed' }
if (-not (Test-Path "$env:ProgramFiles\Filezy\pdfium.dll")) { throw 'pdfium.dll is missing' }
$rule = netsh advfirewall firewall show rule name=Filezy verbose | Out-String; $rule
if ($rule -notmatch 'Filezy\.exe') { throw 'no firewall rule' }
if (-not (Get-Printer -Name Filezy -ErrorAction SilentlyContinue)) { throw 'the Filezy printer is missing' }
# Something colourful behind the window, so the picture shows whether it can be seen through.
Add-Type -AssemblyName System.Drawing
$w = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($w)
$g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 1920, 1080), ([Drawing.Color]::SteelBlue), ([Drawing.Color]::DarkOrange)), 0, 0, 1920, 1080); $w.Save("$env:TEMP\wall.bmp", [Drawing.Imaging.ImageFormat]::Bmp)
Add-Type 'using System.Runtime.InteropServices; public class Wall { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfo(int a, int b, string c, int d); }'
[Wall]::SystemParametersInfo(20, 0, "$env:TEMP\wall.bmp", 3) | Out-Null
Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize EnableTransparency 1 -ErrorAction SilentlyContinue
$env:FILEZY_TEST_PORT = '9333'
$t = Get-Date; Start-Process $exe
$ready = $false
while (-not $ready -and ((Get-Date) - $t).TotalSeconds -lt 60) { try { Invoke-WebRequest http://127.0.0.1:9333/json -UseBasicParsing -TimeoutSec 2 | Out-Null; $ready = $true } catch { Start-Sleep -Milliseconds 100 } }
if (-not $ready) { Shot 'no-window'; Get-CimInstance Win32_Process | Where-Object Name -match 'Filezy|msedgewebview2' | ForEach-Object { $_.Name + ' ' + $_.CommandLine }; throw 'the window does not answer' }
"Window ready after {0:N1} s" -f ((Get-Date) - $t).TotalSeconds
node tests/windows-app.mjs; $code = $LASTEXITCODE
(New-Object -ComObject WScript.Shell).AppActivate('Filezy') | Out-Null; Start-Sleep 1; "Windows build $([Environment]::OSVersion.Version.Build)"
Shot 'desktop'
if ($code) { throw 'the window test failed' }
node tests/windows-more.mjs; $code = $LASTEXITCODE
(New-Object -ComObject WScript.Shell).AppActivate('Filezy') | Out-Null; Start-Sleep 2; Shot 'desktop-glass'
if ($code) { throw 'the second window test failed' }
# An administrator's session registers it for everybody, a normal one for that person.
function Auto { @('HKCU:', 'HKLM:') | ForEach-Object { (Get-ItemProperty "$_\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).Filezy } | Where-Object { $_ } }
"Start-up entry: $(Auto)"; if ("$(Auto)" -notmatch 'Filezy\.exe.*--hidden') { throw 'does not start with Windows' }
# A second start shows the first one instead of running twice.
Start-Process $exe; Start-Sleep 3
if (@(Get-Process Filezy).Count -ne 1) { throw 'running twice' }
# Closing the window leaves the engine on and gives memory back.
(Get-Process Filezy).CloseMainWindow() | Out-Null; Start-Sleep 5
$p = Get-Process Filezy; "Memory with the window closed: {0:N0} MB" -f ($p.WorkingSet64 / 1MB)
if (-not (Get-NetTCPConnection -LocalPort 47800 -State Listen -ErrorAction SilentlyContinue)) { throw 'the engine stopped with the window' }
$c = (Get-Counter '\Process(Filezy)\% Processor Time' -SampleInterval 5).CounterSamples.CookedValue; "Idle processor use: {0:N2} %" -f $c
# Installing over a running copy, then removing it.
Run $setup 'Installing again'
if (-not (Test-Path $exe)) { throw 'upgrade failed' }
Get-Process Filezy -ErrorAction SilentlyContinue | Stop-Process -Force
Run "$env:ProgramFiles\Filezy\uninstall.exe" 'Removing'
# The remover hands over to a copy of itself and returns at once, so wait for that copy to finish.
foreach ($i in 1..60) { Start-Sleep 1; if (-not (Test-Path $exe) -and -not (Auto)) { "Removed after $i s"; break } }
Start-Sleep 2
if (Test-Path $exe) { throw 'not removed' }
if (Auto) { throw 'the start-up entry stayed' }
if (Get-Printer -Name Filezy -ErrorAction SilentlyContinue) { throw 'the printer stayed' }
if (Test-Path -LiteralPath 'HKCU:\Software\Classes\*\shell\Filezy') { throw 'the right-click line stayed' }
if ((netsh advfirewall firewall show rule name=Filezy | Out-String) -match 'Rule Name') { throw 'the firewall rule stayed' }
'WINDOWS INSTALL OK'
} finally { Get-Process Filezy, filezy-headless -ErrorAction SilentlyContinue | Stop-Process -Force }
exit 0
