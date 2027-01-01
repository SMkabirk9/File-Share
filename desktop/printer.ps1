# Adds or removes the printer "Filezy". It uses the PDF driver that comes with Windows and
# writes every page set into one folder, where Filezy picks it up and asks for the real printer.
param([switch]$Remove)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:ProgramData 'Filezy\print'
$port = Join-Path $dir 'page.pdf'
$driver = 'Microsoft Print To PDF'
if ($Remove) {
  Get-Printer -Name Filezy -ErrorAction SilentlyContinue | Remove-Printer -ErrorAction SilentlyContinue
  for ($i = 0; $i -lt 5; $i++) { try { Remove-PrinterPort -Name $port; break } catch { Start-Sleep -Milliseconds 700 } }
  Remove-Item (Split-Path $dir) -Recurse -Force -ErrorAction SilentlyContinue
  exit 0
}
New-Item -ItemType Directory -Force $dir | Out-Null
# Whoever prints writes the file, so every user of this PC may write here.
icacls $dir /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
if (-not (Get-PrinterDriver -Name $driver -ErrorAction SilentlyContinue)) {
  try { Add-PrinterDriver -Name $driver } catch { Enable-WindowsOptionalFeature -Online -NoRestart -FeatureName Printing-PrintToPDFServices-Features | Out-Null; Add-PrinterDriver -Name $driver }
}
if (-not (Get-PrinterPort -Name $port -ErrorAction SilentlyContinue)) { Add-PrinterPort -Name $port }
$p = Get-Printer -Name Filezy -ErrorAction SilentlyContinue
if ($p) { Set-Printer -Name Filezy -DriverName $driver -PortName $port } else { Add-Printer -Name Filezy -DriverName $driver -PortName $port -Comment 'Print on any printer shared with Filezy' }
exit 0
