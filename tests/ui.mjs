// Walks through the interface the way a person would, on a PC and on a phone.
import { device, files, pw } from './lab.mjs'
import { existsSync, readFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { execSync } from 'node:child_process'
import assert from 'node:assert/strict'
const out = process.env.SHOTS
if (out) mkdirSync(out, { recursive: true })
const media = files('/tmp/fz-media', {})
if (!existsSync('/tmp/fz-media/v.mp4')) {
  mkdirSync('/tmp/fz-media', { recursive: true })
  execSync('ffmpeg -loglevel error -y -f lavfi -i testsrc=d=3:s=640x360 -pix_fmt yuv420p /tmp/fz-media/v.webm && ffmpeg -loglevel error -y -f lavfi -i testsrc2=s=1200x800:d=0.1 -frames:v 1 /tmp/fz-media/p.jpg && cp /tmp/fz-media/v.webm /tmp/fz-media/v.mp4')
}
const jpg = readFileSync('/tmp/fz-media/p.jpg'), vid = readFileSync('/tmp/fz-media/v.webm')

const usb = files('/tmp/fz-usb-' + process.pid + '/Kingston', { 'ব্যাকআপ/ডিসেম্বর.zip': 'x'.repeat(900) })
const c = files('/tmp/fz-c-' + process.pid + '/Windows', { 'প্রজেক্ট/নকশা.pdf': '%PDF-1.4', 'সফটওয়্যার/setup.exe': 'MZ' })
const B = await device('ম্যানেজার পিসি', { drives: `fixed:${c};usb:${usb}` })
files(B.home, { 'Desktop/রিপোর্ট ২০২৬.docx': 'x'.repeat(52000), 'Desktop/নোট.txt': 'হিসাবের খসড়া\nমোট ১২,৫০০ টাকা', 'Pictures/ছবি ১.jpg': jpg, 'Pictures/ছবি ২.jpg': jpg, 'Pictures/ভিডিও.webm': vid, 'Downloads/বড় ফাইল.bin': Buffer.alloc(80e6, 7), 'Desktop/বাজেট.xlsx': 'y'.repeat(18000) })
const C = await device('রিসেপশন'), D = await device('একটি বেশ লম্বা নামের পিসি যেটি দোতলার শেষ ঘরে রাখা'), E = await device('Rahim-PC')
files(C.home, { 'অফিসের কাগজ/চিঠি.pdf': '%PDF-1.4' })
const pickme = files('/tmp/fz-pick-' + process.pid, { 'চালান.pdf': 'z'.repeat(3000), 'ভাগ/a.txt': 'a' })
const A = await device('DESKTOP-K1', { pick: { files: join(pickme, 'চালান.pdf'), folder: join(pickme, 'ভাগ') } })
await B.call('/local/settings', { mode: 'open', allow_write: true })
await C.call('/local/settings', { mode: 'limited' }); await C.call('/local/share', { items: [join(C.home, 'অফিসের কাগজ')] })
await D.call('/local/settings', { mode: 'password', password: '1234' }); await E.call('/local/settings', { mode: 'limited' })
const all = [A, B, C, D, E]
let failed = false
const br = await pw.chromium.launch({ env: { ...process.env, LANG: 'C.UTF-8', LC_ALL: 'C.UTF-8' } })
let errs_ = []
try {
  const ctx = await br.newContext({ viewport: { width: 1180, height: 760 }, deviceScaleFactor: 1 }), p = await ctx.newPage()
  const errs = errs_; ctx.setDefaultTimeout(8000)
  p.on('pageerror', (e) => errs.push(String(e))); p.on('console', (m) => { if (m.type() === 'error' && !/40[134]|429|50\d/.test(m.text())) errs.push(m.text()) })
  const shot = async (n, pg = p) => { if (out) { await pg.waitForTimeout(350); await pg.screenshot({ path: `${out}/${n}.png` }) } }
  const b = (name) => p.getByRole('button', { name, exact: true })

  // First start
  await p.goto(A.owner)
  await p.getByLabel('নাম', { exact: true }).fill('হিসাব বিভাগ'); await shot('01-name'); await b('পরের ধাপ').click()
  await shot('02-mode'); await b('ফোল্ডার যোগ করুন').click(); await p.getByText('ভাগ', { exact: true }).waitFor()
  await b('পরের ধাপ').click(); await shot('03-printers'); await b('শুরু করুন').click()
  await p.getByText('এখনো অন্য কোনো ডিভাইস দেখা যাচ্ছে না').waitFor(); await shot('04-alone')
  await Promise.all([B, C, D, E].map((x) => A.know(x))); await B.know(A)
  await p.locator('.card').nth(3).waitFor(); assert.equal(await p.locator('.card').count(), 4); await shot('05-home')

  // Look into a PC, find, preview, copy
  await p.locator('.card .open', { hasText: 'ম্যানেজার' }).click()
  await p.getByRole('option', { name: /Windows/ }).waitFor(); await shot('06-roots')
  await p.getByRole('option').first().dblclick(); await p.getByText('Pictures').dblclick()
  await p.getByText('ছবি ১.jpg').waitFor(); await shot('07-list')
  await b('ছবিসহ').click(); await p.waitForFunction(() => [...document.querySelectorAll('.t img')].length === 2 && [...document.querySelectorAll('.t img')].every((i) => i.naturalWidth)); await shot('08-grid')
  await p.getByText('ছবি ১.jpg').dblclick(); await p.waitForFunction(() => document.querySelector('.stage img')?.naturalWidth === 1200); await shot('09-photo')
  await p.keyboard.press('ArrowRight'); await p.getByText('ছবি ২.jpg').first().waitFor(); await p.keyboard.press('ArrowRight')
  await p.waitForFunction(() => document.querySelector('video')?.videoWidth === 640); await p.keyboard.press('Escape')
  await p.locator('.v').waitFor({ state: 'detached' }); await b('তালিকা').click()
  assert.match(decodeURIComponent(p.url()), /Pictures$/)
  await p.getByText('ছবি ১.jpg').click(); await p.getByText('ভিডিও.webm').click({ modifiers: ['Control'] }); await shot('10-selected')
  await b('এই পিসিতে কপি করুন').click()
  for (let i = 0; i < 100 && !existsSync(join(A.home, 'Downloads/Filezy/ভিডিও.webm')); i++) await p.waitForTimeout(100)
  assert.deepEqual(readFileSync(join(A.home, 'Downloads/Filezy/ছবি ১.jpg')), jpg)
  await p.keyboard.press('Escape'); await p.keyboard.press('Backspace'); await p.getByText('Desktop').waitFor()
  await p.getByPlaceholder('এই ফোল্ডারে খুঁজুন').fill('বাজেট'); await p.getByText('বাজেট.xlsx').waitFor(); await shot('11-search')
  await b('খোঁজা বন্ধ করুন').click(); await p.getByText('Desktop').dblclick(); await p.getByText('নোট.txt').dblclick(); await p.getByText('মোট ১২,৫০০ টাকা').waitFor(); await shot('12-text'); await b('বন্ধ করুন').first().click()
  await p.locator('.v').waitFor({ state: 'detached' })

  // Change things where that is allowed
  await b('নতুন ফোল্ডার').click(); await p.getByRole('dialog').getByLabel('নাম').fill('নতুন কাজ'); await p.keyboard.press('Enter'); await p.getByText('নতুন কাজ').waitFor()
  await p.getByText('নতুন কাজ').click(); await b('নাম বদলান').click(); await p.getByRole('dialog').getByLabel('নাম').fill('পুরনো কাজ'); await p.keyboard.press('Enter'); await p.getByText('পুরনো কাজ').waitFor()
  await p.getByText('পুরনো কাজ').click(); await b('মুছুন').click(); await shot('13-delete'); await p.getByRole('dialog').getByRole('button', { name: 'মুছুন' }).click(); await p.getByText('পুরনো কাজ', { exact: true }).waitFor({ state: 'detached' })
  await b('এই ফোল্ডারে ফাইল রাখুন').click()
  for (let i = 0; i < 100 && !existsSync(join(B.home, 'Desktop/চালান.pdf')); i++) await p.waitForTimeout(100)
  assert(existsSync(join(B.home, 'Desktop/চালান.pdf')))

  // The one with a password
  await p.locator('.side .dev', { hasText: 'লম্বা নামের' }).click(); await p.getByPlaceholder('পাসওয়ার্ড').fill('0000'); await p.keyboard.press('Enter'); await p.getByRole('alert').first().waitFor(); await shot('14-password')
  await p.getByPlaceholder('পাসওয়ার্ড').fill('1234'); await p.keyboard.press('Enter'); await p.getByRole('option').first().waitFor()
  // One that shares nothing
  await p.locator('.side .dev', { hasText: 'Rahim' }).click(); await p.getByText('এই ডিভাইস এখনো কিছু শেয়ার করেনি').waitFor(); await shot('15-nothing')

  // Send, and being asked
  await b('এই ডিভাইসে পাঠান').click(); await shot('16-send'); await b('ফাইল বেছে নিন').click(); await b('আদান-প্রদান').click(); await p.getByText('Rahim-PC-এর সম্মতির অপেক্ষা').waitFor()
  const o = (await E.call('/local/offers')).find((x) => x.state === 'waiting'); await E.call(`/local/offers/${o.id}/accept`, {})
  for (let i = 0; i < 100 && !existsSync(join(E.home, 'Downloads/Filezy/চালান.pdf')); i++) await p.waitForTimeout(50)
  assert(existsSync(join(E.home, 'Downloads/Filezy/চালান.pdf')))
  await b('সব ডিভাইস').click().catch(async () => p.locator('.side .it', { hasText: 'সব ডিভাইস' }).click())
  await B.call('/local/text', { peer: A.id, text: 'https://example.com/ফর্ম' }); await B.call('/local/send', { peer: A.id, items: [join(B.home, 'Downloads/বড় ফাইল.bin')] })
  await p.getByRole('dialog').getByText('১টি ফাইল').waitFor(); await shot('17-asked'); await p.getByRole('dialog').getByRole('button', { name: 'গ্রহণ করুন' }).click()
  await p.goto(p.url().split('#')[0] + '#/moves'); await shot('18-moves')
  await p.goto(p.url().split('#')[0] + '#/share'); await p.getByText('অন্যরা কী করতে পারবে').waitFor(); await shot('19-share')
  await p.goto(p.url().split('#')[0] + '#/prefs'); await p.getByText('ডিভাইসের অনুমতি').waitFor(); await shot('20-settings')
  await p.getByLabel('রং').selectOption('dark'); await p.goto(p.url().split('#')[0] + '#/d/' + B.id); await p.getByRole('option').first().waitFor(); await shot('21-dark')
  await p.goto(p.url().split('#')[0] + '#/prefs'); await p.getByLabel('ভাষা').selectOption('en'); await p.getByText('Device permissions').waitFor(); await p.goto(p.url().split('#')[0] + '#/home'); await shot('22-english-dark')
  await p.goto(p.url().split('#')[0] + '#/prefs'); await p.getByLabel('Language').selectOption('bn')

  // A phone's browser
  const ph = await br.newContext({ ...pw.devices['Pixel 7'], acceptDownloads: true }), m = await ph.newPage()
  m.on('pageerror', (e) => errs.push('phone: ' + e))
  await m.goto(A.web); await m.getByText('ম্যানেজার পিসি').waitFor(); await shot('30-phone-home', m)
  await m.locator('.card .open', { hasText: 'ম্যানেজার' }).tap(); await m.getByRole('option').first().tap(); await m.getByText('Pictures').tap(); await m.getByText('ছবি ১.jpg').waitFor(); await shot('31-phone-files', m)
  await m.getByText('ছবি ১.jpg').tap(); await m.waitForFunction(() => document.querySelector('.stage img')?.naturalWidth === 1200); await shot('32-phone-photo', m)
  await m.goBack(); await m.locator('.v').waitFor({ state: 'detached' }); assert.match(decodeURIComponent(m.url()), /Pictures$/)
  await m.getByLabel('ছবি ২.jpg বাছাই করুন').tap(); await shot('33-phone-selected', m)
  const [dl] = await Promise.all([m.waitForEvent('download'), m.getByRole('button', { name: 'ডাউনলোড করুন' }).tap()]); assert.deepEqual(readFileSync(await dl.path()), jpg); assert.equal(dl.suggestedFilename(), 'ছবি ২.jpg')
  await m.goto(A.web + '/#/home'); await m.getByLabel('Rahim-PC-এ পাঠান').tap()
  await m.locator('.box input[type=file]').setInputFiles([{ name: 'IMG_1.jpg', mimeType: 'image/jpeg', buffer: jpg }, { name: 'IMG_2.jpg', mimeType: 'image/jpeg', buffer: jpg }])
  await m.getByText('সম্মতির অপেক্ষা').waitFor(); await shot('34-phone-sending', m)
  let o2; for (let i = 0; i < 50 && !o2; i++) { o2 = (await E.call('/local/offers')).find((x) => x.state === 'waiting'); await m.waitForTimeout(100) }
  await E.call(`/local/offers/${o2.id}/accept`, {}); await m.getByText('পাঠানো হয়েছে').first().waitFor()
  assert.deepEqual(readFileSync(join(E.home, 'Downloads/Filezy/IMG_2.jpg')), jpg)
  await m.goto(A.web + '/#/prefs'); await shot('35-phone-settings', m)
  // Nothing may stick out sideways on a phone.
  for (const r of ['home', 'moves', 'prefs', 'd/' + B.id, 'd/' + D.id]) { await m.goto(A.web + '/#/' + r); await m.waitForTimeout(300); assert.equal(await m.evaluate(() => document.documentElement.scrollWidth > innerWidth), false, r) }
  await shot('36-phone-password', m)
  assert.deepEqual(errs, [])
  console.log('UI OK')
} catch (e) { failed = true; console.error(e, errs_); if (out) for (const c of br.contexts()) for (const [i, g] of c.pages().entries()) await g.screenshot({ path: `${out}/fail-${i}-${g.viewportSize().width}.png` }) }
await br.close(); all.forEach((d) => d.stop()); process.exit(failed ? 1 : 0)
