// Drives the installed program's own window.
import { device, files, pw } from './lab.mjs'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import os from 'node:os'
import assert from 'node:assert/strict'
const b = await pw.chromium.connectOverCDP('http://127.0.0.1:9333'), c0 = b.contexts()[0]
let p; for (let i = 0; i < 100 && !p; i++) { p = c0.pages().find((x) => x.url().startsWith('http://127.0.0.1')); if (!p) await new Promise((r) => setTimeout(r, 200)) }
if (!p) { console.error('no page', c0.pages().map((x) => x.url())); process.exit(1) }
p.setDefaultTimeout(15000)
const B = await device('ম্যানেজার পিসি')
let bad = 0
try {
  const data = Buffer.alloc(200e6, 'Filezy ')
  files(B.home, { 'ভাগ/বড় ফাইল.bin': data, 'ভাগ/নোট.txt': 'হ্যালো' }); await B.call('/local/settings', { mode: 'limited' }); await B.call('/local/share', { items: [join(B.home, 'ভাগ')] })
  await p.getByRole('button', { name: 'পরের ধাপ' }).click(); await p.screenshot({ path: 'out/app-1.png' }); await p.getByRole('radio', { name: /সবার জন্য খোলা/ }).click(); await p.getByRole('button', { name: 'পরের ধাপ' }).click()
  await p.getByRole('switch').first().waitFor().catch(() => {}); await p.screenshot({ path: 'out/app-2.png' }); await p.getByRole('button', { name: 'শুরু করুন' }).click()
  await p.getByRole('heading', { name: 'আপনার নেটওয়ার্কের ডিভাইস' }).waitFor(); await p.waitForTimeout(3000); await p.screenshot({ path: 'out/app-3.png' })
  await p.evaluate((a) => fetch('/local/add', { method: 'POST', headers: { 'x-fz': '1', 'content-type': 'application/json' }, body: JSON.stringify({ addr: a }) }), `127.0.0.1:${B.port}`)
  await p.locator('.card .open').first().click(); await p.getByRole('option').first().dblclick(); await p.getByText('বড় ফাইল.bin').click()
  const t = Date.now(); await p.getByRole('button', { name: 'এই পিসিতে কপি করুন' }).click()
  const got = join(os.homedir(), 'Downloads/Filezy/বড় ফাইল.bin'); for (let i = 0; i < 600 && !existsSync(got); i++) await p.waitForTimeout(50)
  console.log(`200 MB in ${((Date.now() - t) / 1000).toFixed(1)} s`); assert(readFileSync(got).equals(data)); await p.screenshot({ path: 'out/app-4.png' })
  // The other way: this PC is open, so its drives and personal folder are there.
  const me = await p.evaluate(() => fetch('/x/me').then((r) => r.json())); await B.know({ port: 47800 })
  const roots = await B.call(`/x/p/${me.id}/roots`); console.log(roots); assert(roots.some((r) => r.kind === 'drive' && r.size > 1e9) && roots.some((r) => r.kind === 'home'))
  const c = roots.find((r) => r.kind === 'drive'), l = await B.call(`/x/p/${me.id}/list?root=${c.id}&path=`); assert(l.some((e) => e.n === 'Windows')); assert(!l.some((e) => /recycle|System Volume/i.test(e.n)))
  const home = await B.call(`/x/p/${me.id}/list?root=home&path=`); assert(!home.some((e) => e.n === 'AppData')); assert.equal((await B.call(`/x/p/${me.id}/list?root=home&path=AppData`)).error, 'not_found')
  assert.equal((await B.call(`/x/p/${me.id}/list?root=${c.id}&path=${encodeURIComponent(os.homedir().slice(3).replaceAll('\\', '/') + '/APPDAT~1')}`)).error, 'not_found')
  console.log('WINDOWS APP OK')
} catch (e) { bad = 1; console.error(e); await p.screenshot({ path: 'out/app-fail.png' }) }
B.stop(); process.exit(bad)
