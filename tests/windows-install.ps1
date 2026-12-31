# Installs the finished program the way a person would, uses it, and removes it.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force out | Out-Null
$setup = (Get-ChildItem target/release/bundle/nsis/*.exe)[0].FullName
"Installer: {0:N1} MB" -f ((Get-Item $setup).Length / 1MB)
Start-Process $setup -ArgumentList '/S' -Wait
$exe = "$env:ProgramFiles\Filezy\Filezy.exe"
if (-not (Test-Path $exe)) { throw 'not installed' }
if (-not (Test-Path "$env:ProgramFiles\Filezy\pdfium.dll")) { throw 'pdfium.dll is missing' }
$rule = netsh advfirewall firewall show rule name=Filezy verbose | Out-String; $rule
if ($rule -notmatch 'Filezy\.exe') { throw 'no firewall rule' }
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9333'
$t = Get-Date; Start-Process $exe
for ($i = 0; $i -lt 150; $i++) { try { Invoke-WebRequest http://127.0.0.1:9333/json -UseBasicParsing | Out-Null; break } catch { Start-Sleep -Milliseconds 200 } }
"Window ready after {0:N1} s" -f ((Get-Date) - $t).TotalSeconds
node tests/windows-app.mjs; $code = $LASTEXITCODE
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $m = New-Object Drawing.Bitmap $b.Width, $b.Height; [Drawing.Graphics]::FromImage($m).CopyFromScreen(0, 0, 0, 0, $m.Size); $m.Save("$pwd\out\desktop.png")
if ($code) { exit 1 }
if (-not (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run).Filezy) { throw 'does not start with Windows' }
# A second start shows the first one instead of running twice.
Start-Process $exe; Start-Sleep 3
if (@(Get-Process Filezy).Count -ne 1) { throw 'running twice' }
# Closing the window leaves the engine on and gives memory back.
(Get-Process Filezy).CloseMainWindow() | Out-Null; Start-Sleep 5
$p = Get-Process Filezy; "Memory with the window closed: {0:N0} MB" -f ($p.WorkingSet64 / 1MB)
if (-not (Get-NetTCPConnection -LocalPort 47800 -State Listen -ErrorAction SilentlyContinue)) { throw 'the engine stopped with the window' }
$c = (Get-Counter '\Process(Filezy)\% Processor Time' -SampleInterval 5).CounterSamples.CookedValue; "Idle processor use: {0:N2} %" -f $c
# Installing over a running copy, then removing it.
Start-Process $setup -ArgumentList '/S' -Wait
if (-not (Test-Path $exe)) { throw 'upgrade failed' }
Get-Process Filezy -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Process "$env:ProgramFiles\Filezy\uninstall.exe" -ArgumentList '/S' -Wait; Start-Sleep 5
if (Test-Path $exe) { throw 'not removed' }
if ((netsh advfirewall firewall show rule name=Filezy | Out-String) -match 'Rule Name') { throw 'the firewall rule stayed' }
'WINDOWS INSTALL OK'
