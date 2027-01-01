// Uses the Android app on an emulator together with a PC.
import { device, files, pw } from './lab.mjs'
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync, chmodSync, existsSync, rmSync, readFileSync as read } from 'node:fs'
import { join } from 'node:path'
import assert from 'node:assert/strict'
const out = process.env.SHOTS || 'shots'; mkdirSync(out, { recursive: true })
const adb = (...a) => execFileSync('adb', a, { maxBuffer: 1e8, timeout: 90000 }), sh = (c) => adb('shell', c).toString().trim(), nap = (t) => new Promise((r) => setTimeout(r, t))
const log = () => adb('logcat', '-d').toString().split('\n').filter((l) => /filezy|print|AndroidRuntime|ActivityTaskManager/i.test(l)).slice(-1500).join('\n')
const cap = (n) => writeFileSync(`${out}/${n}.png`, adb('exec-out', 'screencap', '-p'))
const until = async (f, w, n = 100) => { for (let i = 0; i < n; i++) { if (await f()) return; await nap(300) } throw new Error('waited in vain: ' + w) }
// Tap something outside the app's page, found by its words.
// The driver knows no ignore-case flag.
async function tap(re, timeout = 15000) { await dv.tap({ text: re }, { timeout }); await nap(1200) }
let dv
// A stand-in for the PC's printing system, which notes what reaches the paper.
const bin = files('/tmp/fz-bin-' + process.pid, { lpstat: '#!/bin/sh\necho Office-Laser\n', lp: '#!/bin/sh\nfor f; do :; done\ncp "$f" /tmp/fz-paper.pdf\necho "$@" > /tmp/fz-paper.txt\n' }); for (const f of ['lpstat', 'lp']) chmodSync(join(bin, f), 0o755)
const PC = await device('অফিস পিসি', { env: { PATH: bin + ':' + process.env.PATH } })
let bad = 0
setTimeout(() => { console.error('took too long'); try { cap('fail'); writeFileSync(`${out}/log.txt`, log()) } catch {} process.exit(1) }, 600000).unref()
try {
  files(PC.home, { 'ভাগ/ছবি.jpg': Buffer.alloc(30e6, 'photo'), 'ভাগ/নোট.txt': 'হ্যালো' }); await PC.call('/local/settings', { mode: 'limited', printers: ['Office-Laser'] }); await PC.call('/local/share', { items: [join(PC.home, 'ভাগ')] })
  adb('install', '-r', 'android/app/build/outputs/apk/debug/app-debug.apk'); sh('pm grant com.filezy.app android.permission.POST_NOTIFICATIONS')
  adb('forward', 'tcp:48800', 'tcp:47800'); adb('forward', 'tcp:48801', 'tcp:47801')
  sh('am start -W -n com.filezy.app/.MainActivity')
  ;[dv] = await pw._android.devices(); dv.setDefaultTimeout(30000)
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
  await PC.call('/local/send', { peer: phone, items: [join(PC.home, 'ভাগ/নোট.txt')] }); await p.getByRole('dialog').getByText('১টি ফাইল').waitFor(); await nap(600); cap('6-asked'); assert(await p.evaluate(() => { const d = document.querySelector('[role=dialog]').getBoundingClientRect(); return [...document.querySelectorAll('.toast')].every((x) => x.getBoundingClientRect().bottom <= d.top) }), 'a note covers the question'); await p.getByRole('dialog').getByRole('button', { name: 'গ্রহণ করুন' }).click()
  await until(() => sh('cat "/sdcard/Download/Filezy/নোট.txt" 2>/dev/null || true') === 'হ্যালো', 'the sent file'); console.log('send to phone OK')
  // Share a file and a folder with the system's own choosers.
  sh('mkdir -p /sdcard/Pictures/Holiday/Day1 && echo one > /sdcard/Pictures/Holiday/Day1/one.txt && echo two > /sdcard/Pictures/Holiday/two.txt'); sh('content call --uri content://media --method scan_volume --arg external_primary || true')
  await p.goto(p.url().split('#')[0] + '#/share'); await p.getByRole('button', { name: 'ফোল্ডার যোগ করুন' }).click(); await nap(2500); cap('7-chooser')
  await tap(/^Pictures$/); await tap(/^Holiday$/); cap('7c'); await tap(/^(USE THIS FOLDER|Use this folder)$/); await tap(/^(ALLOW|Allow)$/); await p.getByText('“Holiday” শেয়ার করবেন?').waitFor(); await nap(500); cap('7d-who'); await p.getByRole('dialog').getByRole('button', { name: 'শেয়ার করুন' }).click(); await p.getByRole('dialog').waitFor({ state: 'detached' })
  await p.getByText('Holiday').waitFor(); await nap(800); cap('8-shared')
  let roots = await PC.call(`/x/p/${phone}/roots`); assert.equal(roots[0].name, 'Holiday')
  const l = await PC.call(`/x/p/${phone}/list?root=${roots[0].id}&path=`); console.log(l); assert.deepEqual(l.map((e) => e.n), ['Day1', 'two.txt'])
  const j = await PC.call('/local/fetch', { peer: phone, root: roots[0].id, items: [''], names: ['Holiday'] }); await until(async () => (await PC.call('/local/jobs')).find((x) => x.id === j.id).state === 'done', 'the folder on the PC')
  const { readFileSync } = await import('node:fs'); assert.equal(readFileSync(join(PC.home, 'Downloads/Filezy/Holiday/Day1/one.txt'), 'utf8'), 'one\n'); console.log('folder from phone OK')
  adb('push', 'desktop/icons/128x128.png', '/sdcard/Pictures/Holiday/Day1/p.png'); await PC.call(`/x/p/${phone}/list?root=${roots[0].id}&path=Day1`); const th = await PC.get(`/x/p/${phone}/thumb?root=${roots[0].id}&path=Day1%2Fp.png`); assert.equal(th[0], 200, String(th[1])); assert(th[1][0] === 255 && th[1][1] === 216); console.log('small picture OK')
  for (const q of ['..%2F..', 'Day1%2F..%2F..%2FDCIM']) assert((await PC.call(`/x/p/${phone}/list?root=${roots[0].id}&path=${q}`)).error)
  await p.getByRole('button', { name: 'ছবি, ভিডিও বা ফাইল যোগ করুন' }).click(); await nap(2000); cap('9-files'); await tap(/^two\.txt/); await tap(/^(SELECT|Select|OPEN|Open)$/, 3000).catch(() => {}); await p.getByRole('dialog').getByRole('button', { name: 'শেয়ার করুন' }).click(); await p.getByRole('dialog').waitFor({ state: 'detached' }); await p.getByText('two.txt').first().waitFor()
  await nap(800); cap('9b-shared'); roots = await PC.call(`/x/p/${phone}/roots`); const f = roots.find((x) => x.name === 'two.txt'); assert.equal(f.kind, 'file'); assert(!(await PC.call(`/x/p/${phone}/list?root=home&path=`)).length)
  // From the share menu of another app.
  sh('am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT Salam -n com.filezy.app/.MainActivity'); await p.getByText('লেখাটি কোথায় পাঠাবেন?').waitFor(); await p.getByRole('dialog').getByText('অফিস পিসি').click(); await nap(300); cap('10-to'); await p.getByRole('dialog').getByRole('button', { name: 'পাঠান', exact: true }).click()
  await until(async () => (await PC.call('/local/offers')).some((o) => o.text === 'Salam'), 'the text'); console.log('share menu OK')
  // Another app's print menu reaches the PC's printer.
  rmSync('/tmp/fz-paper.pdf', { force: true }); rmSync('/tmp/fz-paper.txt', { force: true }); console.log(sh('am start -W -n com.filezy.app/.PrintTest 2>&1')); await nap(5000); cap('10b-print')
  await tap(/Select a printer|Save as PDF/); await nap(4000); cap('10c-printers'); await tap(/All printers/, 3000).catch(() => {}); await nap(4000); cap('10d-all'); await tap(/Office-Laser/); await nap(3000); cap('10e-chosen')
  await dv.tap({ res: 'com.android.printspooler:id/print_button' }); await tap(/^OK$/, 5000).catch(() => {}); await until(() => existsSync('/tmp/fz-paper.pdf') && existsSync('/tmp/fz-paper.txt') && read('/tmp/fz-paper.txt', 'utf8').includes('Chalan 42'), 'the paper'); cap('10f-printed'); console.log('print menu OK', read('/tmp/fz-paper.txt', 'utf8')); sh('am start -W -n com.filezy.app/.MainActivity'); await nap(1500)
  // With the app in the background others still reach it.
  sh('input keyevent HOME'); await nap(20000); assert.equal((await PC.call(`/x/p/${phone}/roots`)).length, 2)
  await PC.call('/local/send', { peer: phone, items: [join(PC.home, 'ভাগ/নোট.txt')] }); await until(() => sh('dumpsys notification --noredact').includes('ফাইল পাঠাতে চায়') || sh('dumpsys notification --noredact').includes('wants to send'), 'the notification'); sh('cmd statusbar expand-notifications'); await nap(1500); cap('11-background'); sh('cmd statusbar collapse'); console.log('background OK')
  // Shares survive a restart of the phone app.
  sh('am force-stop com.filezy.app'); sh('am start -W -n com.filezy.app/.MainActivity'); await until(async () => { const r = await PC.call(`/x/p/${phone}/roots`); return r.length === 2 }, 'the shares after a restart'); console.log('restart OK')
  // The finished, shrunk build starts too.
  sh('pm uninstall com.filezy.app'); adb('install', 'android/app/build/outputs/apk/release/app-release.apk'); sh('am start -W -n com.filezy.app/.MainActivity')
  await until(async () => { try { return (await (await fetch('http://127.0.0.1:48801/x/me')).json()).phone } catch { return false } }, 'the release build'); await nap(3000); cap('12-release')
  console.log('ANDROID OK')
} catch (e) { bad = 1; console.error(e); try { cap('fail'); writeFileSync(`${out}/log.txt`, log()) } catch {} }
PC.stop(); process.exit(bad)
