// Prints through the interface on a real CUPS queue (Linux only; Windows printing has its own test).
import { device, files, pw } from './lab.mjs'
import { readdirSync, statSync, writeFileSync } from 'node:fs'
import { execSync } from 'node:child_process'
import assert from 'node:assert/strict'
const spool = process.env.HOME + '/PDF', count = () => { try { return readdirSync(spool).filter((f) => f.endsWith('.pdf')).map((f) => statSync(spool + '/' + f).mtimeMs).reduce((a, b) => Math.max(a, b), 0) } catch { return 0 } }
const B = await device('ম্যানেজার পিসি'), dir = B.home
const { chromium } = pw, br = await chromium.launch()
{ const g = await br.newPage(); await g.setContent('<h1>বাংলা চালান</h1><p>মোট ১২,৫০০</p><div style="page-break-before:always">২</div><div style="page-break-before:always">৩</div>'); writeFileSync('/tmp/fz-doc.pdf', await g.pdf({ format: 'A4' })); await g.close() }
const A = await device('হিসাব', { pick: { files: '/tmp/fz-doc.pdf' } })
let bad = 0
try {
  await B.call('/local/settings', { mode: 'limited', printers: ['Office_Printer'] }); await A.call('/local/settings', { mode: 'limited' }); await A.know(B)
  const ctx = await br.newContext({ viewport: { width: 1180, height: 760 } }); ctx.setDefaultTimeout(15000)
  const p = await ctx.newPage(); await p.goto(A.owner)
  let n = count()
  await p.getByRole('button', { name: 'ফাইল প্রিন্ট করুন' }).click(); await p.getByRole('button', { name: 'ফাইল বেছে নিন' }).click(); await p.getByText('fz-doc.pdf').waitFor()
  await p.getByLabel('পাতা').fill('1-2'); if (process.env.SHOTS) await p.screenshot({ path: process.env.SHOTS + '/40-print.png' })
  await p.getByRole('dialog').getByRole('button', { name: 'প্রিন্ট করুন', exact: true }).click(); await p.getByText('Office_Printer-এ প্রিন্ট পাঠানো হয়েছে।').waitFor()
  for (let i = 0; i < 100 && count() === n; i++) await p.waitForTimeout(100)
  assert(count() > n)
  await p.waitForTimeout(800)
  const f = readdirSync(spool).map((x) => spool + '/' + x).sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0]
  assert.match(execSync(`pdfinfo "${f}"`).toString(), /Pages:\s+2/)
  // From a phone
  n = count()
  const ph = await br.newContext(pw.devices['Pixel 7']); ph.setDefaultTimeout(15000); const m = await ph.newPage(); await m.goto(A.web)
  await m.getByLabel('ম্যানেজার পিসি-এর প্রিন্টারে প্রিন্ট করুন').tap(); await m.locator('.box input[type=file]').setInputFiles('/tmp/fz-doc.pdf')
  await m.getByRole('button', { name: 'প্রিন্ট করুন', exact: true }).tap(); await m.getByText('Office_Printer-এ প্রিন্ট পাঠানো হয়েছে।').waitFor()
  for (let i = 0; i < 100 && count() === n; i++) await m.waitForTimeout(100)
  assert(count() > n)
  // A printer that is not shared cannot be reached
  assert.equal((await A.call(`/x/p/${B.id}/print?name=a.pdf&printer=Other`, {})).error, 'no_printer')
  assert.equal((await A.call(`/x/p/${B.id}/print?name=a.exe&printer=Office_Printer`, {})).error, 'kind')
  console.log('PRINT OK')
} catch (e) { bad = 1; console.error(e) }
await br.close(); A.stop(); B.stop(); process.exit(bad)
