# Prints on a real Windows printer queue that writes to a file, then looks at the pages.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force C:\fz, out | Out-Null
if (-not (Get-PrinterDriver -Name 'Microsoft Print To PDF' -ErrorAction SilentlyContinue)) { Add-PrinterDriver -Name 'Microsoft Print To PDF' }
Add-PrinterPort -Name 'C:\fz\out.pdf'
Add-Printer -Name 'Filezy Test' -DriverName 'Microsoft Print To PDF' -PortName 'C:\fz\out.pdf'
node tests/windows-print.mjs
if ($LASTEXITCODE) { exit 1 }
