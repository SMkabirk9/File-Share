// Uses the Android app on an emulator together with a PC.
import { device, files, pw } from './lab.mjs'
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const out = process.env.SHOTS || 'shots'; mkdirSync(out, { recursive: true })
const adb = (...a) => execFileSync('adb', a, { maxBuffer: 1e8, timeout: 90000 }), sh = (c) => adb('shell', c).toString().trim(), nap = (t) => new Promise((r) => setTimeout(r, t))
const cap = (n) => writeFileSync(`${out}/${n}.png`, adb('exec-out', 'screencap', '-p'))
const until = async (f, w, n = 100) => { for (let i = 0; i < n; i++) { if (await f()) return; await nap(300) } throw new Error('waited in vain: ' + w) }
// Tap something outside the app's page, found by its words.
async function tap(re, n = 40) {
  for (let i = 0; i < n; i++) {
    sh('uiautomator dump /sdcard/w.xml >/dev/null 2>&1'); const x = adb('exec-out', 'cat', '/sdcard/w.xml').toString()
    for (const m of x.matchAll(/<node [^>]*>/g)) { const t = /(?: text| content-desc)="([^"]+)"/g; if ([...m[0].matchAll(t)].some((v) => re.test(v[1]))) { const [, a, b, c, d] = m[0].match(/bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/).map(Number); sh(`input tap ${(a + c) >> 1} ${(b + d) >> 1}`); await nap(1200); return } }
    await nap(400)
  }
  throw new Error('not on screen: ' + re)
}
const PC = await device('অফিস পিসি')
let bad = 0
setTimeout(() => { console.error('took too long'); try { cap('fail'); writeFileSync(`${out}/log.txt`, adb('logcat', '-d', '-t', '1500')) } catch {} process.exit(1) }, 480000).unref()
try {
  files(PC.home, { 'ভাগ/ছবি.jpg': Buffer.alloc(30e6, 'photo'), 'ভাগ/নোট.txt': 'হ্যালো' }); await PC.call('/local/settings', { mode: 'limited' }); await PC.call('/local/share', { items: [join(PC.home, 'ভাগ')] })
  adb('install', '-r', 'android/app/build/outputs/apk/debug/app-debug.apk'); sh('pm grant com.filezy.app android.permission.POST_NOTIFICATIONS')
  adb('forward', 'tcp:48800', 'tcp:47800'); adb('forward', 'tcp:48801', 'tcp:47801')
  sh('am start -W -n com.filezy.app/.MainActivity')
  const [dv] = await pw._android.devices(); dv.setDefaultTimeout(30000)
  const p = await (await dv.webView({ pkg: 'com.filezy.app' })).page(); p.setDefaultTimeout(15000)
  await p.getByRole('button', { name: /পরের ধাপ/ }).waitFor(); cap('1-name'); await p.getByRole('button', { name: /পরের ধাপ/ }).click(); await p.getByText('এই ফোন থেকে কী শেয়ার করবেন?').waitFor(); cap('2-share'); await p.getByRole('button', { name: 'শুরু করুন' }).click()
  await p.getByText('এখনো অন্য কোনো ডিভাইস').waitFor(); cap('3-home')
  await p.evaluate((a) => fetch('/local/add', { method: 'POST', headers: { 'x-fz': '1', 'content-type': 'application/json' }, body: JSON.stringify({ addr: a }) }), `10.0.2.2:${PC.port}`)
  await p.locator('.card .open').first().click(); await p.getByRole('option').first().click(); await p.getByText('ছবি.jpg').waitFor(); cap('4-files')
  await p.getByLabel('ছবি.jpg বাছাই করুন').click(); await p.getByRole('button', { name: 'ফোনে কপি করুন' }).click()
  await until(() => /^30000000$/.test(sh('stat -c %s "/sdcard/Download/Filezy/ছবি.jpg" 2>/dev/null || true')), 'the copied file'); cap('5-copied'); console.log('copy to phone OK')
  // The PC sends; the phone is asked.
  const r = await PC.know({ port: 48800 }); assert(r.id, JSON.stringify(r)); const phone = r.id
  assert.deepEqual(await PC.call(`/x/p/${phone}/roots`), [])
  await PC.call('/local/send', { peer: phone, items: [join(PC.home, 'ভাগ/নোট.txt')] }); await p.getByRole('dialog').getByText('১টি ফাইল').waitFor(); cap('6-asked'); await p.getByRole('dialog').getByRole('button', { name: 'গ্রহণ করুন' }).click()
  await until(() => sh('cat "/sdcard/Download/Filezy/নোট.txt" 2>/dev/null || true') === 'হ্যালো', 'the sent file'); console.log('send to phone OK')
  // Share a file and a folder with the system's own choosers.
  sh('mkdir -p /sdcard/Pictures/Holiday/Day1 && echo one > /sdcard/Pictures/Holiday/Day1/one.txt && echo two > /sdcard/Pictures/Holiday/two.txt && echo hello > /sdcard/Download/letter.txt'); sh('content call --uri content://media --method scan_volume --arg external_primary || true')
  await p.goto(p.url().split('#')[0] + '#/share'); await p.getByRole('button', { name: 'ফোল্ডার যোগ করুন' }).click(); await nap(2500); cap('7-chooser')
  await tap(/^Show roots$/); cap('7b'); await tap(/^(Android SDK built|sdk_gphone|Pixel|Internal)/i); await tap(/^Pictures$/); await tap(/^Holiday$/); cap('7c'); await tap(/^use this folder$/i); await tap(/^allow$/i)
  await p.getByText('Holiday').waitFor(); cap('8-shared')
  let roots = await PC.call(`/x/p/${phone}/roots`); assert.equal(roots[0].name, 'Holiday')
  const l = await PC.call(`/x/p/${phone}/list?root=${roots[0].id}&path=`); console.log(l); assert.deepEqual(l.map((e) => e.n), ['Day1', 'two.txt'])
  const j = await PC.call('/local/fetch', { peer: phone, root: roots[0].id, items: [''], names: ['Holiday'] }); await until(async () => (await PC.call('/local/jobs')).find((x) => x.id === j.id).state === 'done', 'the folder on the PC')
  const { readFileSync } = await import('node:fs'); assert.equal(readFileSync(join(PC.home, 'Downloads/Filezy/Holiday/Day1/one.txt'), 'utf8'), 'one\n'); console.log('folder from phone OK')
  for (const q of ['..%2F..', 'Day1%2F..%2F..%2FDCIM']) assert((await PC.call(`/x/p/${phone}/list?root=${roots[0].id}&path=${q}`)).error)
  await p.getByRole('button', { name: 'ছবি, ভিডিও বা ফাইল যোগ করুন' }).click(); await nap(2000); cap('9-files'); await tap(/^letter\.txt/); await tap(/^(select|open)$/i, 5).catch(() => {}); await p.getByText('letter.txt').waitFor()
  roots = await PC.call(`/x/p/${phone}/roots`); const f = roots.find((x) => x.name === 'letter.txt'); assert.equal(f.kind, 'file'); assert(!(await PC.call(`/x/p/${phone}/list?root=home&path=`)).length)
  // From the share menu of another app.
  sh('am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT Salam -n com.filezy.app/.MainActivity'); await p.getByText('কোন ডিভাইসে পাঠাবেন?').waitFor(); cap('10-to'); await p.getByRole('dialog').getByRole('button', { name: 'অফিস পিসি' }).click()
  await until(async () => (await PC.call('/local/offers')).some((o) => o.text === 'Salam'), 'the text'); console.log('share menu OK')
  // With the app in the background others still reach it.
  sh('input keyevent HOME'); await nap(20000); assert.equal((await PC.call(`/x/p/${phone}/roots`)).length, 2)
  await PC.call('/local/send', { peer: phone, items: [join(PC.home, 'ভাগ/নোট.txt')] }); await until(() => sh('dumpsys notification --noredact').includes('ফাইল পাঠাতে চায়') || sh('dumpsys notification --noredact').includes('wants to send'), 'the notification'); sh('cmd statusbar expand-notifications'); await nap(1500); cap('11-background'); sh('cmd statusbar collapse'); console.log('background OK')
  // Shares survive a restart of the phone app.
  sh('am force-stop com.filezy.app'); sh('am start -W -n com.filezy.app/.MainActivity'); await until(async () => { const r = await PC.call(`/x/p/${phone}/roots`); return r.length === 2 }, 'the shares after a restart'); console.log('restart OK')
  // The finished, shrunk build starts too.
  sh('pm uninstall com.filezy.app'); adb('install', 'android/app/build/outputs/apk/release/app-release.apk'); sh('am start -W -n com.filezy.app/.MainActivity')
  await until(async () => { try { return (await (await fetch('http://127.0.0.1:48801/x/me')).json()).phone } catch { return false } }, 'the release build'); await nap(3000); cap('12-release')
  console.log('ANDROID OK')
} catch (e) { bad = 1; console.error(e); try { cap('fail'); writeFileSync(`${out}/log.txt`, adb('logcat', '-d', '-t', '1500')) } catch {} }
PC.stop(); process.exit(bad)
