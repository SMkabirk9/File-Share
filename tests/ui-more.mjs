// The second walk through the interface: sharing with a time and with chosen devices, pins, searching everywhere, live view, clashes.
import { device, files, pw } from './lab.mjs'
import { existsSync, readFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const out = process.env.SHOTS
if (out) mkdirSync(out, { recursive: true })
const tmp = files('/tmp/fz-more-' + process.pid, { 'চালান.pdf': 'z'.repeat(3000), 'ভাগ/a.txt': 'a', 'কাগজ/মূল্য তালিকা.txt': 'দাম' })
const page = createServer((_, r) => r.end(JSON.stringify({ tag_name: 'v9.1.0', html_url: 'https://github.com/SMkabirk9/File-Share/releases/tag/v9.1.0' }))).listen(0, '127.0.0.1')
await new Promise((ok) => page.once('listening', ok))
const A = await device('হিসাব বিভাগ', { pick: { files: join(tmp, 'চালান.pdf'), folder: join(tmp, 'ভাগ') }, env: { FILEZY_COPIED: join(tmp, 'কাগজ'), FILEZY_LAUNCHED: join(tmp, 'launched'), FILEZY_UPDATES: `http://127.0.0.1:${page.address().port}/` } })
const B = await device('PC2 ম্যানেজার'), C = await device('PC3 রিসেপশন'), D = await device('PC4 গুদাম')
files(B.home, { 'Desktop/রিপোর্ট ২০২৬.docx': 'x'.repeat(52000), 'Desktop/setup.exe': 'MZ', 'Desktop/নোট.txt': 'খসড়া' }); files(C.home, { 'Desktop/রিপোর্ট পুরনো.docx': 'x'.repeat(2000) })
writeFileSync(join(tmp, 'ভিডিও.mp4'), Buffer.alloc(60e6, 5)); writeFileSync(join(tmp, 'ছবি.zip'), Buffer.alloc(40e6, 5))
await A.call('/local/settings', { mode: 'limited', theme: process.env.THEME || 'auto' }); for (const x of [B, C]) await x.call('/local/settings', { mode: 'open' }); await D.call('/local/settings', { mode: 'password', password: '1234' })
for (const x of [B, C, D]) { await A.know(x); await x.know(A) }
let failed = false
const br = await pw.chromium.launch({ env: { ...process.env, LANG: 'C.UTF-8', LC_ALL: 'C.UTF-8' } }), errs = []
const until = async (f, what) => { for (let i = 0; i < 150; i++) { const v = await f(); if (v) return v; await new Promise((r) => setTimeout(r, 100)) } throw new Error('waited for ' + what) }
try {
  const ctx = await br.newContext({ viewport: { width: 1180, height: 760 } }), p = await ctx.newPage(); ctx.setDefaultTimeout(8000)
  p.on('pageerror', (e) => errs.push(String(e))); p.on('console', (m) => { if (m.type() === 'error' && !/40[1345]|415|429|50\d/.test(m.text())) errs.push(m.text()) })
  const shot = async (n, g = p) => { if (out) { await g.waitForTimeout(350); await g.screenshot({ path: `${out}/${n}.png` }) } }
  const b = (name) => p.getByRole('button', { name, exact: true }), dlg = p.getByRole('dialog'), to = (r) => p.goto(p.url().split('#')[0] + '#/' + r)
  await p.goto(A.owner); await p.locator('.card').nth(2).waitFor()

  // A newer version is told once and can be put off.
  await p.getByText('Filezy 9.1.0 এসেছে').waitFor(); await b('PC4 গুদাম পিন করুন').click(); await p.getByText('উপরে পিন করা হয়েছে').waitFor(); await shot('40-home'); await b('পরে').click(); await p.getByText('Filezy 9.1.0 এসেছে').waitFor({ state: 'detached' })
  assert.match(await p.locator('.card .nm').first().textContent(), /PC4/)

  // One search over every device
  await p.getByLabel('সব ডিভাইসে একসাথে ফাইল খুঁজুন').fill('রিপোর্ট'); await p.keyboard.press('Enter')
  await p.getByText('রিপোর্ট ২০২৬.docx').waitFor(); await p.getByText('রিপোর্ট পুরনো.docx').waitFor(); await p.getByText('“PC4 গুদাম” পাসওয়ার্ড দিয়ে বন্ধ').waitFor(); await shot('41-find')
  // A document opens in this PC's own program and is not kept.
  await p.getByText('রিপোর্ট ২০২৬.docx').click(); const f = await until(() => existsSync(join(tmp, 'launched')) && readFileSync(join(tmp, 'launched'), 'utf8'), 'the program'); assert.equal(readFileSync(f).length, 52000); assert(!existsSync(join(A.home, 'Downloads/Filezy')))
  await b('রিপোর্ট ২০২৬.docx যে ফোল্ডারে আছে সেটি খুলুন').click(); await p.getByText('নোট.txt', { exact: true }).click(); await b('খুলে দেখুন').waitFor(); await shot('42-open')
  await p.getByText('setup.exe').click(); assert.equal(await b('খুলে দেখুন').count(), 0)
  await b('Desktop পিন করুন').click(); await p.locator('.side .it', { hasText: 'Desktop' }).waitFor()

  // The same name twice: the person decides.
  const mine = join(A.home, 'Downloads/Filezy/নোট.txt')
  await p.getByText('নোট.txt', { exact: true }).click(); await b('এই পিসিতে কপি করুন').click(); await until(() => existsSync(mine), 'the copy'); writeFileSync(mine, 'আমার বদলানো')
  await p.getByText('নোট.txt', { exact: true }).click(); await b('এই পিসিতে কপি করুন').click(); await dlg.getByText('“নোট.txt” নামে আগে থেকেই একটি আছে').waitFor(); await shot('43-clash'); await dlg.getByRole('button', { name: 'বাদ দিন' }).click(); await dlg.waitFor({ state: 'detached' }); await p.waitForTimeout(300); assert.equal(readFileSync(mine, 'utf8'), 'আমার বদলানো')
  await p.getByText('নোট.txt', { exact: true }).click(); await b('এই পিসিতে কপি করুন').click(); await dlg.getByRole('button', { name: 'দুটোই রাখুন' }).click(); await until(() => existsSync(mine.replace('.txt', ' (2).txt')), 'both'); assert.equal(readFileSync(mine, 'utf8'), 'আমার বদলানো')

  // Pasting files copied in Windows asks who gets them, and for how long.
  await to('home'); await p.locator('.card').first().waitFor(); await p.keyboard.press('Control+v'); await dlg.getByText('“কাগজ” শেয়ার করবেন?').waitFor()
  await dlg.getByText('নির্দিষ্ট ডিভাইস').click(); await dlg.getByText('PC2 ম্যানেজার').click(); await dlg.getByLabel('কতক্ষণ শেয়ার থাকবে?').selectOption('3600'); await shot('44-share'); await dlg.getByRole('button', { name: 'শেয়ার করুন' }).click(); await dlg.waitFor({ state: 'detached' })
  let sh = (await A.call('/local/state')).shares[0]; assert.equal(sh.only[0].name, 'PC2 ম্যানেজার'); assert(Math.abs(sh.until - Date.now() / 1000 - 3600) < 20)
  assert.equal((await B.call(`/x/p/${A.id}/roots`)).length, 1); assert.equal((await C.call(`/x/p/${A.id}/roots`)).length, 0)
  await to('share'); await p.getByText('PC2 ম্যানেজার').last().waitFor(); await A.call('/local/share', { ids: [sh.id], only: sh.only, until: Math.floor(Date.now() / 1000) - 5 }, 'PUT')
  await p.getByText('সময় শেষ, এখন কেউ দেখতে পাচ্ছে না').waitFor(); assert.equal((await B.call(`/x/p/${A.id}/roots`)).length, 0); await shot('45-ended'); await b('আবার চালু করুন').click(); await dlg.getByText('সবাই', { exact: true }).click(); await dlg.getByLabel('কতক্ষণ শেয়ার থাকবে?').selectOption('0'); await dlg.getByRole('button', { name: 'ঠিক আছে' }).click(); await dlg.waitFor({ state: 'detached' }); assert.equal((await C.call(`/x/p/${A.id}/roots`)).length, 1)
  await p.getByRole('switch', { name: 'ফাইল শেয়ারিং' }).click(); await until(async () => !(await A.call('/local/state')).sharing, 'off'); assert.equal((await C.call(`/x/p/${A.id}/roots`)).length, 0); await p.getByRole('switch', { name: 'ফাইল শেয়ারিং' }).click()

  // To several devices at once
  await to('home'); await b('পাঠান').click(); await dlg.getByRole('button', { name: 'ফাইল বেছে নিন' }).click(); await dlg.getByText('PC2 ম্যানেজার').click(); await dlg.getByText('PC3 রিসেপশন').click(); await shot('46-several'); await dlg.getByRole('button', { name: '২টি ডিভাইসে পাঠান' }).click()
  for (const x of [B, C]) { const o = await until(async () => (await x.call('/local/offers')).find((o) => o.state === 'waiting'), 'the offer'); await x.call(`/local/offers/${o.id}/accept`, {}); await until(() => existsSync(join(x.home, 'Downloads/Filezy/চালান.pdf')), 'the sent file') }

  // Who is taking what, right now
  await A.call('/local/share', { items: [join(tmp, 'ভিডিও.mp4'), join(tmp, 'ছবি.zip')] }); await to('prefs'); await p.getByLabel('কপির সর্বোচ্চ গতি').selectOption('5242880'); await until(async () => (await A.call('/local/state')).limit, 'the limit')
  await p.getByLabel('PC3 রিসেপশন কী করতে পারবে').selectOption('w'); await until(async () => (await A.call('/local/state')).rights[0]?.write, 'the right'); await shot('47-settings')
  const rs = await B.call(`/x/p/${A.id}/roots`), r = (k) => rs.find((x) => x.name === k).id
  await B.call('/local/fetch', { peer: A.id, root: r('ভিডিও.mp4'), items: [''], names: ['ভিডিও.mp4'] }); await C.call('/local/fetch', { peer: A.id, root: r('ছবি.zip'), items: [''], names: ['ছবি.zip'] })
  await p.locator('.side .it', { hasText: 'লাইভ' }).click(); await p.getByText('২টি ডিভাইস এখন এই পিসির').waitFor(); await p.waitForTimeout(3000); await shot('48-live'); assert.equal(await p.getByRole('progressbar').count(), 2)
  await b('PC2 ম্যানেজার-কে থামান').click(); await p.getByText('পুরোটা নেয়নি').waitFor(); await p.getByText('১টি ডিভাইস এখন এই পিসির').waitFor(); await shot('49-stopped')
  assert.equal((await until(async () => (await B.call('/local/jobs')).find((j) => j.state === 'error'), 'the stop')).error, 'stopped')
  await A.call('/local/settings', { limit: 0 }); await until(async () => (await C.call('/local/jobs')).some((j) => j.state === 'done'), 'the rest')

  // What happened is in the history; the list can be emptied without touching a file.
  await to('history'); await p.getByText('PC2 ম্যানেজার থেকে কপি না করে খুলে দেখেছেন').first().waitFor(); await shot('50-history')
  await to('share'); await b('তালিকা খালি করুন').click(); await dlg.getByRole('button', { name: 'খালি করুন' }).click(); await until(async () => !(await A.call('/local/state')).shares.length, 'empty'); assert(existsSync(join(tmp, 'ভিডিও.mp4'))); await b('ফিরিয়ে আনুন').click(); await until(async () => (await A.call('/local/state')).shares.length === 3, 'back')

  // Nothing may stick out on a narrow window, and English has every page too.
  await p.setViewportSize({ width: 390, height: 800 }); for (const x of ['home', 'live', 'history', 'share', 'prefs', 'moves', 'find/' + encodeURIComponent('রিপোর্ট')]) { await to(x); await p.waitForTimeout(400); await shot('5x-narrow-' + x.split('/')[0]); assert.equal(await p.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, x) }
  await A.call('/local/settings', { lang: 'en' }); await p.setViewportSize({ width: 1180, height: 760 }); await to('live'); await p.getByText('Nobody is using a file now').waitFor(); await shot('51-english')
  assert.deepEqual(errs, [])
  console.log('UI MORE OK')
} catch (e) { failed = true; console.error(e, errs); if (out) for (const c of br.contexts()) for (const g of c.pages()) await g.screenshot({ path: `${out}/fail.png` }) }
await br.close(); [A, B, C, D].forEach((d) => d.stop()); page.close(); process.exit(failed ? 1 : 0)
