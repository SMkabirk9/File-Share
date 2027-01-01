// The ways into Filezy from the rest of Windows: pasting in Explorer, the right-click line, its own printer, opening without a copy.
import { device, files, pw } from './lab.mjs'
import { existsSync, readFileSync, mkdirSync, copyFileSync, statSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import os from 'node:os'
import assert from 'node:assert/strict'
const ps = (s, t = 60000) => execFileSync('powershell.exe', ['-NoProfile', '-Sta', '-Command', s], { encoding: 'utf8', timeout: t }).trim()
const until = async (f, what, s = 30) => { for (let i = 0; i < s * 10; i++) { const v = await f(); if (v) return v; await new Promise((r) => setTimeout(r, 100)) } throw new Error('waited for ' + what) }
const b = await pw.chromium.connectOverCDP('http://127.0.0.1:9333'), p = b.contexts()[0].pages().find((x) => x.url().startsWith('http://127.0.0.1'))
p.setDefaultTimeout(15000)
const shot = (n) => p.screenshot({ path: `out/${n}.png` }), to = (r) => p.evaluate((r) => { location.hash = '#/' + r }, r), dlg = p.getByRole('dialog')
const call = (u, body, method) => p.evaluate(([u, body, method]) => fetch(u, { method: method || (body ? 'POST' : 'GET'), headers: { 'x-fz': '1', 'content-type': 'application/json' }, body: body && JSON.stringify(body) }).then((r) => r.json()), [u, body, method])
const B = await device('রিসেপশন'), tmp = join(os.tmpdir(), 'fz-more')
let bad = 0
try {
  files(B.home, { 'ভাগ/খাতা/হিসাব ১.txt': 'এক', 'ভাগ/খাতা/ভেতরে/হিসাব ২.txt': 'দুই', 'ভাগ/বড়.bin': Buffer.alloc(30e6, 7), 'ভাগ/লেখা.txt': 'শুধু দেখা' }); copyFileSync('desktop/icons/128x128.png', join(B.home, 'ভাগ/ছবি.png'))
  await B.call('/local/settings', { mode: 'limited', receive: 'auto' }); await B.call('/local/share', { items: [join(B.home, 'ভাগ')] })
  const pr = (await B.call('/local/printers')).map((x) => x.name); console.log(pr); assert(pr.includes('Filezy Test')); assert(!pr.includes('Filezy')); await B.call('/local/settings', { printers: ['Filezy Test'] })
  await call('/local/add', { addr: `127.0.0.1:${B.port}` }); await to('home')
  await p.locator('.card .open', { hasText: 'রিসেপশন' }).click(); await p.getByRole('option').first().dblclick(); await p.getByText('খাতা', { exact: true }).waitFor()

  // Small pictures come from Windows itself.
  const r = await p.evaluate(async ([id, root]) => { const r = await fetch(`/x/p/${id}/thumb?root=${root}&path=${encodeURIComponent('ছবি.png')}`), a = new Uint8Array(await r.arrayBuffer()); return [r.status, a[0], a[1], a.length] }, [B.id, (await B.call(`/x/p/${B.id}/roots`))[0].id]); console.log('small picture', r); assert.deepEqual(r.slice(0, 3), [200, 255, 216])

  // Ctrl+C here, paste in an Explorer folder.
  const dst = join(tmp, 'পেস্ট'); mkdirSync(dst, { recursive: true })
  await p.getByText('খাতা', { exact: true }).click(); await p.getByText('বড়.bin').click({ modifiers: ['Control'] }); await p.keyboard.press('Control+c'); await p.getByText('কপি হয়েছে। এখন যেকোনো ফোল্ডারে').waitFor(); await shot('more-1-copied')
  console.log('formats', ps("Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Clipboard]::GetDataObject().GetFormats() -join ', '"))
  execFileSync('cmd.exe', ['/c', 'start', '', 'explorer.exe', dst])
  console.log(ps(`Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    Add-Type 'using System; using System.Runtime.InteropServices; public class W { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, int f, int e); }'
    $sh = New-Object -ComObject Shell.Application; $w = $null
    for ($i = 0; $i -lt 60 -and -not $w; $i++) { Start-Sleep -Milliseconds 250; $w = $sh.Windows() | Where-Object { $_.LocationName -eq 'পেস্ট' } | Select-Object -First 1 }
    if (-not $w) { 'no Explorer window' } else {
      Start-Sleep 2; [W]::keybd_event(18, 0, 0, 0); [W]::SetForegroundWindow([IntPtr]$w.HWND) | Out-Null; [W]::keybd_event(18, 0, 2, 0); Start-Sleep 1; [W]::keybd_event(27, 0, 0, 0); [W]::keybd_event(27, 0, 2, 0); Start-Sleep 1; [Windows.Forms.SendKeys]::SendWait('^v')
      for ($i = 0; $i -lt 160; $i++) { Start-Sleep -Milliseconds 250; [Windows.Forms.Application]::DoEvents(); if ((Test-Path '${join(dst, 'বড়.bin')}') -and (Get-Item '${join(dst, 'বড়.bin')}').Length -eq 30000000 -and (Test-Path '${join(dst, 'খাতা/ভেতরে/হিসাব ২.txt')}')) { break } }
      Start-Sleep 1; 'pasted after ' + $i * 250 + ' ms'
    }
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $m = New-Object Drawing.Bitmap $b.Width, $b.Height; [Drawing.Graphics]::FromImage($m).CopyFromScreen(0, 0, 0, 0, $m.Size); $m.Save((Join-Path '${process.cwd()}' 'out\\more-1b-explorer.png'))
    if ($w) { $w.Quit() }`, 120000))
  assert.equal(statSync(join(dst, 'বড়.bin')).size, 30e6); assert(readFileSync(join(dst, 'বড়.bin')).equals(Buffer.alloc(30e6, 7))); assert.equal(readFileSync(join(dst, 'খাতা/ভেতরে/হিসাব ২.txt'), 'utf8'), 'দুই'); console.log('PASTE OK')

  // Files copied in Explorer, pasted here: to be shared, after a question.
  ps(`$c = New-Object System.Collections.Specialized.StringCollection; $c.Add('${join(dst, 'খাতা')}') | Out-Null; Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Clipboard]::SetFileDropList($c)`)
  await to('home'); await p.locator('.card').first().waitFor(); await p.keyboard.press('Control+v'); await dlg.getByText('“খাতা” শেয়ার করবেন?').waitFor(); await shot('more-2-paste-here'); await p.keyboard.press('Escape'); await dlg.waitFor({ state: 'detached' })

  // Opened in the PC's own program, without a copy.
  await p.locator('.card .open', { hasText: 'রিসেপশন' }).click(); await p.getByRole('option').first().dblclick(); await p.getByText('লেখা.txt').dblclick(); await p.getByText('শুধু দেখা').waitFor(); await p.getByRole('button', { name: 'অন্য প্রোগ্রামে খুলুন' }).click()
  const seen = await until(() => ps("(Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'Filezy|filezy' -and $_.Name -notmatch 'Filezy|msedge|powershell' }).CommandLine"), 'the other program'); console.log('opened by', seen); assert(!existsSync(join(os.homedir(), 'Downloads/Filezy/লেখা.txt'))); await p.keyboard.press('Escape')

  // The line in Explorer's right-click menu, for three files at once.
  const exe = join(process.env.ProgramFiles, 'Filezy/Filezy.exe'); files(tmp, { 'ক.txt': '1', 'খ ও গ.txt': '2', 'ঘ.txt': '3' })
  console.log(ps("(Get-ItemProperty -LiteralPath 'HKCU:\\Software\\Classes\\*\\shell\\Filezy').'(default)'; (Get-ItemProperty -LiteralPath 'HKCU:\\Software\\Classes\\*\\shell\\Filezy\\command').'(default)'"))
  ps(['ক.txt', 'খ ও গ.txt', 'ঘ.txt'].map((f) => `Start-Process '${exe}' -ArgumentList '--send','"${join(tmp, f)}"'`).join(';')); await dlg.getByText('৩টি জিনিস কোথায় পাঠাবেন?').waitFor(); await shot('more-3-send'); await p.keyboard.press('Escape'); await dlg.waitFor({ state: 'detached' })
  ps(`(New-Object -ComObject Shell.Application).Namespace('${tmp}').ParseName('ক.txt').InvokeVerb('Filezy'); Start-Sleep 3`); await dlg.getByText('“ক.txt” কোথায় পাঠাবেন?').waitFor(); await dlg.getByText('রিসেপশন').click(); await dlg.getByRole('button', { name: 'পাঠান', exact: true }).click(); await until(() => existsSync(join(B.home, 'Downloads/Filezy/ক.txt')), 'the sent file'); console.log('RIGHT CLICK OK')

  // Any program's print menu: "Filezy" asks for the real printer.
  const paper = 'C:\\fz\\out.pdf'; const before = existsSync(paper) ? statSync(paper).mtimeMs : 0
  ps("Add-Type -AssemblyName System.Drawing; $d = New-Object Drawing.Printing.PrintDocument; $d.DocumentName = 'Chalan 42'; $d.PrinterSettings.PrinterName = 'Filezy'; $d.PrintController = New-Object Drawing.Printing.StandardPrintController; $d.add_PrintPage({ param($s, $e) $e.Graphics.DrawString('From another program', (New-Object Drawing.Font 'Arial', 30), [Drawing.Brushes]::Black, 80, 80) }); $d.Print()")
  await dlg.getByText('Chalan 42').waitFor({ timeout: 40000 }); await dlg.locator('option', { hasText: 'Filezy Test' }).waitFor({ state: 'attached' }); await shot('more-4-print'); await dlg.getByRole('button', { name: 'প্রিন্ট করুন' }).click(); await dlg.getByText('প্রিন্ট পাঠানো হয়েছে').waitFor({ timeout: 40000 })
  await until(() => existsSync(paper) && statSync(paper).mtimeMs > before && statSync(paper).size > 500, 'the paper'); console.log('PRINT FROM ANY PROGRAM OK'); await p.getByText('পাঠানো হয়েছে।').waitFor(); await p.getByRole('dialog').getByRole('button', { name: 'বন্ধ করুন' }).last().click()
  await to('prefs'); await p.getByText('যেকোনো প্রোগ্রাম থেকে প্রিন্ট').waitFor(); await p.getByText('চালু আছে', { exact: true }).waitFor()

  // The dark grey glass over the coloured desktop; the picture of the whole screen is taken after this.
  await call('/local/settings', { theme: 'glass' }); await to('live'); await p.waitForTimeout(800); await shot('more-5-live'); await to('home'); console.log('see-through', await p.evaluate(() => 'clear' in document.documentElement.dataset))
  console.log('WINDOWS MORE OK')
} catch (e) { bad = 1; console.error(e); await shot('more-fail') }
B.stop(); process.exit(bad)
