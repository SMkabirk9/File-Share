// One shared state, and every call to the program behind this page.
export const s = $state({ me: null, peers: [], st: null, jobs: [], offers: [], prints: [], log: 0, toasts: [], dlg: null, lost: false, lang: 'bn', theme: 'auto', route: ['home'], drop: null, over: 0, up: [], live: { now: [], count: 0, old: [] } })

export const t = (bn, en) => (s.lang === 'en' ? en : bn)
export const n = (x) => Number(x).toLocaleString(s.lang === 'en' ? 'en-US' : 'bn-BD')

export function size(b) {
  if (b == null) return ''
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (b >= 1000 && i < 4) { b /= 1024; i++ }
  return n(i && b < 10 ? Math.round(b * 10) / 10 : Math.round(b)) + ' ' + u[i]
}
/** "Today", "Yesterday" or the date, for headings. */
export function day(sec) {
  const d = new Date(sec * 1000), k = (x) => x.toDateString(), y = new Date(); y.setDate(y.getDate() - 1)
  return k(d) === k(new Date()) ? t('আজ', 'Today') : k(d) === k(y) ? t('গতকাল', 'Yesterday') : d.toLocaleDateString(s.lang === 'en' ? 'en-GB' : 'bn-BD', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
}
export function when(sec, time) {
  if (!sec) return ''
  const d = new Date(sec * 1000), now = new Date(), l = s.lang === 'en' ? 'en-GB' : 'bn-BD'
  return time || d.toDateString() === now.toDateString() ? d.toLocaleTimeString(l, { hour: 'numeric', minute: '2-digit', hour12: true, ...(s.lang === 'en' ? {} : { dayPeriod: 'short' }) })
    : d.toLocaleDateString(l, { day: 'numeric', month: 'short', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' })
}
export function left(sec) {
  if (!isFinite(sec) || sec < 0) return ''
  if (sec < 60) return t(`আর ${n(Math.max(1, Math.round(sec)))} সেকেন্ড`, `${Math.max(1, Math.round(sec))} s left`)
  if (sec < 3600) return t(`আর ${n(Math.round(sec / 60))} মিনিট`, `${Math.round(sec / 60)} min left`)
  return t(`আর ${n(Math.round(sec / 360) / 10)} ঘণ্টা`, `${Math.round(sec / 360) / 10} h left`)
}

export class Fault extends Error { constructor(code, info, status) { super(code); this.code = code; this.info = info; this.status = status } }

export async function api(path, body, method) {
  let r
  const o = { method: method || (body === undefined ? 'GET' : 'POST'), headers: {} }
  if (o.method !== 'GET') o.headers['x-fz'] = '1'
  if (body !== undefined) { o.headers['content-type'] = 'application/json'; o.body = JSON.stringify(body) }
  try { r = await fetch(path, o) } catch { throw new Fault('gone') }
  if (!r.ok) { let v = {}; try { v = await r.json() } catch {} throw new Fault(v.error || 'failed', v.info, r.status) }
  return r.json()
}

/** Results that arrive line by line. */
export async function stream(path, on, signal) {
  const r = await fetch(path, { signal })
  if (!r.ok) { let v = {}; try { v = await r.json() } catch {} throw new Fault(v.error || 'failed', v.info, r.status) }
  const rd = r.body.getReader(), dec = new TextDecoder()
  let buf = ''
  for (;;) {
    const { done, value } = await rd.read()
    buf += done ? '' : dec.decode(value, { stream: true })
    const l = buf.split('\n')
    buf = l.pop()
    const v = l.filter(Boolean).map((x) => JSON.parse(x))
    if (v.length) on(v)
    if (done) return
  }
}

export function why(e) {
  const c = typeof e === 'string' ? e : e?.code, i = e?.info
  const m = {
    gone: ['প্রোগ্রামের সঙ্গে যোগাযোগ নেই। Filezy চালু আছে কি না দেখুন।', 'No contact with the program. Check that Filezy is running.'],
    offline: ['ডিভাইসটি এখন পাওয়া যাচ্ছে না। সেটি চালু ও একই নেটওয়ার্কে আছে কি না দেখুন।', 'This device cannot be reached. Check that it is on and on the same network.'],
    password: ['পাসওয়ার্ড দরকার।', 'A password is needed.'],
    wrong: [i ? `পাসওয়ার্ড মেলেনি। আর ${n(i)} বার চেষ্টা করা যাবে।` : 'পাসওয়ার্ড মেলেনি। কিছুক্ষণ পরে আবার চেষ্টা করুন।', i ? `Wrong password. ${i} tries left.` : 'Wrong password. Try again in a while.'],
    wait: [`অনেকবার ভুল হয়েছে। ${n(i || 60)} সেকেন্ড পরে চেষ্টা করুন।`, `Too many wrong tries. Try again in ${i || 60} seconds.`],
    blocked: ['এই ডিভাইসটি আপনাকে ব্লক করে রেখেছে।', 'This device has blocked you.'],
    browser_off: ['এই ডিভাইসে ব্রাউজার দিয়ে ঢোকা বন্ধ রাখা আছে।', 'Browser access is turned off on this device.'],
    not_found: ['জিনিসটি আর সেখানে নেই, অথবা আর শেয়ার করা নেই।', 'It is no longer there, or no longer shared.'],
    denied: ['উইন্ডোজ এটি খোলার অনুমতি দেয়নি।', 'The system did not allow opening this.'],
    read_only: ['এই ডিভাইসে শুধু দেখা ও কপি করা যায়, পরিবর্তন করা যায় না।', 'This device allows viewing and copying only.'],
    receive_off: ['এই ডিভাইস কিছু গ্রহণ করছে না।', 'This device is not accepting anything.'],
    declined: ['ওপাশ থেকে নেওয়া হয়নি।', 'The other side declined.'],
    no_space: ['ডিস্কে যথেষ্ট জায়গা নেই।', 'There is not enough disk space.'],
    write: ['ফাইলটি এখানে লেখা যায়নি। ফোল্ডারটি ঠিক আছে কি না দেখুন।', 'The file could not be written here. Check the folder.'],
    changed: ['কপি চলার সময় ফাইলটি বদলে গেছে।', 'The file changed during the copy.'],
    exists: ['এই নামে আগে থেকেই একটি আছে।', 'That name is already taken.'],
    short: ['কমপক্ষে ৪টি অক্ষর বা সংখ্যা দিন।', 'Use at least 4 characters.'],
    need_password: ['আগে একটি পাসওয়ার্ড দিন।', 'Set a password first.'],
    bad_folder: ['এই ফোল্ডারে লেখা যায় না। অন্যটি বেছে নিন।', 'This folder cannot be written to. Choose another.'],
    bad_address: ['ঠিকানাটি ঠিক নয়। যেমন: 192.168.0.5', 'That address is not right. Example: 192.168.0.5'],
    nobody: ['এই ঠিকানায় Filezy পাওয়া যায়নি।', 'No Filezy found at that address.'],
    no_printer: ['প্রিন্টারটি পাওয়া যাচ্ছে না।', 'The printer cannot be found.'],
    kind: ['এই ধরনের ফাইল প্রিন্ট করা যায় না।', 'This kind of file cannot be printed.'],
    no_office: ['প্রিন্টারের পিসিতে Microsoft Office বা LibreOffice নেই। ফাইলটি PDF করে প্রিন্ট দিন।', 'The PC with the printer has no Microsoft Office or LibreOffice. Save the file as PDF and print that.'],
    convert_failed: ['Office ফাইলটি খোলা যায়নি। PDF করে প্রিন্ট দিন।', 'The Office file could not be opened. Save it as PDF and print that.'],
    convert_slow: ['Office ফাইলটি খুলতে অনেক সময় লাগছে। PDF করে প্রিন্ট দিন।', 'The Office file took too long. Save it as PDF and print that.'],
    pdf_locked: ['PDF ফাইলটি পাসওয়ার্ড দিয়ে বন্ধ করা।', 'The PDF is locked with a password.'],
    bad_file: ['ফাইলটি নষ্ট, খোলা যাচ্ছে না।', 'The file is damaged and cannot be opened.'],
    no_pages: ['ওই নম্বরের কোনো পাতা নেই।', 'There are no pages with those numbers.'],
    busy: ['এখন অনেক কাজ জমে আছে। একটু পরে চেষ্টা করুন।', 'Too much is waiting right now. Try again shortly.'],
    empty: ['ফোল্ডারটি খালি, পাঠানোর মতো কিছু নেই।', 'The folder is empty, there is nothing to send.'],
    refused: ['ওপাশ থেকে অনুমতি মেলেনি।', 'The other side did not allow it.'],
    started: ['প্রিন্ট শুরু হয়ে গেছে, আর বাতিল করা যাবে না।', 'Printing has started and can no longer be cancelled.'],
    cannot_delete: ['মোছা যায়নি। ফাইলটি হয়তো অন্য প্রোগ্রামে খোলা আছে।', 'It could not be deleted. Another program may have it open.'],
    stopped: ['এই ডিভাইসের মালিক কপি থামিয়ে দিয়েছে।', 'The owner of this device stopped the copy.'],
    no_open: ['এই ধরনের ফাইল কপি না করে খোলা যায় না। আগে কপি করুন।', 'This kind of file cannot be opened without copying it first.'],
    no_program: ['ফাইলটি খোলার মতো কোনো প্রোগ্রাম এই ডিভাইসে নেই। কপি করে রাখতে পারেন।', 'No program on this device opens this file. You can still copy it.'],
    no_dialog: ['এখান থেকে ফাইল বাছাই করা যায় না।', 'Files cannot be chosen here.'],
  }[c]
  return m ? t(...m) : t('কাজটি হয়নি। আবার চেষ্টা করুন।', 'That did not work. Try again.') + (typeof i === 'string' ? ` (${i})` : '')
}

let tid = 0
export function toast(text, o = {}) {
  const id = ++tid
  // A "started" note has done its work once anything newer comes.
  s.toasts = [...s.toasts.filter((x) => !x.brief), { id, text, ...o }]
  if (s.toasts.length > 4) s.toasts.shift()
  setTimeout(() => { s.toasts = s.toasts.filter((x) => x.id !== id) }, o.stay || (o.bad ? 8000 : 4500))
}
export const fail = (e) => toast(why(e), { bad: true })
export const tell = (p) => p.catch(fail)

export function go(...r) { location.hash = '#/' + r.map(encodeURIComponent).join('/') }
export function readRoute() { s.route = (location.hash.slice(2) || 'home').split('/').map(decodeURIComponent) }

export const dev = (id) => s.peers.find((p) => p.id === id)
export const q = encodeURIComponent
export const at = (id, rest) => `/x/p/${id}/${rest}`
export const url = (id, it, dl) => at(id, `file?root=${q(it.root)}&path=${q(it.path)}&name=${q(it.name)}${dl ? '&dl=1' : ''}`)

const get = { peers: async () => { s.peers = await api('/x/peers') }, st: async () => { const v = await api('/local/state'); s.st = v; s.lang = v.lang; s.theme = v.theme; if (v.dropped) s.drop = v.dropped; if (s.me) s.me.name = v.name },
  jobs: async () => { s.jobs = await api('/local/jobs') }, offers: async () => { s.offers = await api('/local/offers') }, prints: async () => { s.prints = await api('/local/prints') }, live: async () => { s.live = await api('/local/live') } }
// Many events in a row lead to one reload, never to a pile of them.
const run = {}
export function load(k) {
  if (run[k]) { run[k] = 2; return }
  run[k] = 1
  get[k]().then(() => { s.lost = false }, (e) => { if (e.code === 'gone') s.lost = true }).finally(() => setTimeout(() => { const again = run[k] === 2; run[k] = 0; if (again) load(k) }, 150))
}

export async function begin() {
  const me = await api('/x/me')
  s.lang = me.lang; s.theme = me.theme
  if (!me.owner) { s.lang = localStorage.lang || s.lang; s.theme = localStorage.theme || 'auto' }
  await Promise.all(me.owner ? [get.peers(), get.st(), get.jobs(), get.offers(), get.prints(), get.live()] : [get.peers()])
  s.me = me
  if (!me.owner) {
    setInterval(() => { if (!document.hidden) load('peers') }, 4000)
    document.addEventListener('visibilitychange', () => { if (!document.hidden) load('peers') })
    return
  }
  const es = new EventSource('/local/events')
  let first = true
  es.onopen = () => { if (!first) for (const k in get) load(k); first = false; s.lost = false }
  es.onerror = () => { s.lost = true }
  es.onmessage = (m) => {
    const e = JSON.parse(m.data)
    if (e.t === 'settings') load('st')
    else if (e.t === 'peers') load('peers')
    else if (e.t === 'jobs') load('jobs')
    else if (e.t === 'job') { const i = s.jobs.findIndex((j) => j.id === e.job.id); if (i >= 0) s.jobs[i] = e.job; else load('jobs') }
    else if (e.t === 'offers' || e.t === 'offer') load('offers')
    else if (e.t === 'prints') load('prints')
    else if (e.t === 'live') s.live = e.live
    else if (e.t === 'log') s.log++
    else if (e.t === 'finished') toast(e.job.get ? t(`“${e.job.title}” কপি হয়েছে`, `“${e.job.title}” copied`) : t(`“${e.job.title}” পাঠানো হয়েছে`, `“${e.job.title}” sent`), e.job.get ? { act: t('দেখুন', 'Show'), run: () => tell(api('/local/open', { path: e.job.dest })) } : {})
    else if (e.t === 'failed') toast(`“${e.job.title}”: ${why(e.job.error)}`, { bad: true })
    else if (e.t === 'received') toast(t(`${e.offer.name} থেকে ফাইল এসেছে`, `Files arrived from ${e.offer.name}`), { act: t('দেখুন', 'Show'), run: () => tell(api('/local/open', { path: e.path })) })
    else if (e.t === 'text') { load('offers'); toast(t(`${e.offer.name} একটি লেখা পাঠিয়েছে`, `${e.offer.name} sent a text`), { act: t('পড়ুন', 'Read'), run: () => go('moves') }) }
    else if (e.t === 'usb') toast(t(`নতুন ড্রাইভ: ${e.name}। অন্যদের সঙ্গে শেয়ার করবেন?`, `New drive: ${e.name}. Share it with others?`), { stay: 30000, act: t('শেয়ার করুন', 'Share'), run: () => tell(api('/local/usb', { serial: e.serial, on: true })) })
    else if (e.t === 'dropped') s.drop = e
    else if (e.t === 'clash') load('jobs')
    else if (e.t === 'over') s.over = e.n
    else if (e.t === 'all') for (const k in get) load(k)
  }
}

export const pinned = (peer, root = '', path = '') => s.st?.pins.some((x) => x.peer === peer && x.root === root && x.path === path)
/** Keeps a device, or a folder on it, at the top. Pressed again, it goes back. */
export function pin(peer, root = '', path = '', name = '') {
  const on = !pinned(peer, root, path)
  return tell(api('/local/pin', { on, pin: { peer, root, path, name: name || dev(peer)?.name || '', at: dev(peer)?.name || '' } }).then(() => toast(on ? t('উপরে পিন করা হয়েছে', 'Pinned to the top') : t('পিন খোলা হয়েছে', 'Unpinned'))))
}
/** Pinned devices first, the rest as they were. */
export const sorted = () => [...s.peers.filter((p) => pinned(p.id)), ...s.peers.filter((p) => !pinned(p.id))]

export async function set(v) { try { await api('/local/settings', v); await get.st(); return true } catch (e) { fail(e); return false } }
export async function pick(kind) { try { return await api('/local/pick', { kind }) } catch (e) { fail(e); return [] } }

// ---------- looking ----------
// What a browser cannot play goes straight to the PC's own player.
const ELSE = /\.(avi|wmv|flv|mpe?g|wma|amr|ts|vob)$/i
/** True when it can be shown right here. Otherwise it opens in this device's own program, without being kept. */
export function look(id, it) {
  if (canShow(KIND(it.name)) && !(s.me.owner && ELSE.test(it.name))) return true
  if (s.me.owner) outside(id, it)
  else toast(t('এই ধরনের ফাইল ব্রাউজারে দেখা যায় না। ডাউনলোড করে খুলুন।', 'A browser cannot show this kind of file. Download it to open it.'))
  return false
}
export async function outside(id, it) {
  try { await api('/local/fetch', { peer: id, root: it.root, items: [it.path], names: [it.name], open: true }); toast(t(`“${it.name}” খোলা হচ্ছে…`, `Opening “${it.name}”…`), { brief: true, stay: it.size > 5e7 ? 9000 : 3500 }) } catch (e) { fail(e) }
}

// ---------- copying ----------
const by = (items) => { const m = new Map(); for (const i of items) m.set(i.root, [...(m.get(i.root) || []), i]); return m }

export async function copy(id, items, dest = '') {
  if (s.me.owner) {
    try {
      for (const [root, v] of by(items)) await api('/local/fetch', { peer: id, root, items: v.map((i) => i.path), names: v.map((i) => i.name), dest })
      toast(t('কপি শুরু হয়েছে', 'Copy started'), { act: t('অগ্রগতি', 'Progress'), run: () => go('moves'), brief: true })
    } catch (e) { fail(e) }
    return
  }
  for (const [root, v] of by(items)) {
    const one = v.length === 1
    save(one && !v[0].dir ? url(id, v[0], true) : at(id, `zip?root=${q(root)}&items=${q(JSON.stringify(v.map((i) => i.path)))}&name=${q(one ? v[0].name : 'Filezy')}`))
    await new Promise((r) => setTimeout(r, 600))
  }
  toast(t('ডাউনলোড শুরু হয়েছে', 'Download started'))
}
function save(u) { const a = document.createElement('a'); a.href = u; a.download = ''; document.body.append(a); a.click(); a.remove() }

/** To one device, or to several at once. */
export async function send(ids, paths, where = {}) {
  try { for (const id of [].concat(ids)) await api('/local/send', { peer: id, items: paths, ...where }); toast(t('পাঠানো শুরু হয়েছে', 'Sending started'), { act: t('অগ্রগতি', 'Progress'), run: () => go('moves'), brief: true }) } catch (e) { fail(e) }
}

/** From a phone browser: ask first, then upload, continuing where a lost connection left off. */
export async function upload(id, files, where = {}) {
  const p = dev(id)
  s.up.push({ id: Math.random(), name: files.length > 1 ? `${files[0].name} +${files.length - 1}` : files[0].name, to: p?.name, total: files.reduce((a, f) => a + f.size, 0), got: 0, state: 'asking', error: '' })
  const u = s.up[s.up.length - 1]
  go('moves')
  const nap = (ms) => new Promise((r) => setTimeout(r, ms))
  try {
    const ask = (clash) => api(at(id, 'offer'), { files: files.map((f) => ({ name: f.name, size: f.size, mtime: Math.floor((f.lastModified || 0) / 1000) })), ...where, ...(where.root ? { ask: true, clash } : {}) })
    let o = await ask('')
    if (o.state === 'clash') {
      const how = await new Promise((ok) => (s.dlg = { k: 'taken', names: o.names, count: o.count, where: p?.name, pick: ok }))
      if (!how) { u.state = 'cancelled'; return }
      o = await ask(how)
    }
    let st
    do { st = await api(at(id, `offer/${o.id}`)); if (u.state === 'cancelled') return void api(at(id, `offer/${o.id}`), {}, 'DELETE').catch(() => {}) } while (st.state === 'waiting')
    if (st.state === 'declined') throw new Fault('declined')
    u.state = 'running'
    let base = 0
    for (let i = 0; i < files.length; i++) {
      let from = 0, bad = 0
      while (files[i].size) {
        if (u.state === 'cancelled') return void api(at(id, `offer/${o.id}`), {}, 'DELETE').catch(() => {})
        try {
          await new Promise((ok, no) => {
            const x = new XMLHttpRequest()
            x.open('PUT', at(id, `offer/${o.id}/${i}?offset=${from}`))
            x.setRequestHeader('x-fz', '1')
            x.upload.onprogress = (e) => { u.got = base + from + e.loaded; if (u.state === 'cancelled') x.abort() }
            x.onload = () => { let v = {}; try { v = JSON.parse(x.responseText) } catch {} ; x.status < 300 && v.done ? ok() : no(new Fault(v.error || 'failed', v.info, x.status)) }
            x.onerror = x.onabort = () => no(new Fault('gone'))
            x.send(from ? files[i].slice(from) : files[i])
          })
          break
        } catch (e) {
          if (u.state === 'cancelled') continue
          if (['no_space', 'declined', 'not_found', 'write'].includes(e.code) || ++bad > 30) throw e
          await nap(1500)
          try { const g = await api(at(id, `offer/${o.id}`)); const r = g.files.find((f) => f[0] === i); from = r ? r[1] : 0; if (r && r[2]) break } catch {}
        }
      }
      base += files[i].size
      u.got = base
    }
    u.state = 'done'
    toast(t('পাঠানো হয়েছে', 'Sent'))
  } catch (e) { u.state = 'error'; u.error = why(e); fail(e) }
}

export const KIND = (name) => {
  const e = name.includes('.') ? name.split('.').pop().toLowerCase() : ''
  if (/^(jpe?g|png|gif|webp|bmp|avif|ico)$/.test(e)) return 'image'
  if (/^(mp4|m4v|webm|mov|mkv|avi|3gp|wmv|flv|mpe?g)$/.test(e)) return 'video'
  if (/^(mp3|m4a|aac|wav|ogg|opus|flac|wma|amr)$/.test(e)) return 'audio'
  if (e === 'pdf') return 'pdf'
  if (/^(txt|log|csv|md|json|xml|ini|html?|css|js|py|srt|sql|yml|yaml)$/.test(e)) return 'text'
  if (/^(docx?|rtf|odt)$/.test(e)) return 'doc'
  if (/^(xlsx?|ods)$/.test(e)) return 'sheet'
  if (/^(pptx?|odp)$/.test(e)) return 'slides'
  if (/^(zip|rar|7z|tar|gz|iso)$/.test(e)) return 'zip'
  if (/^(exe|msi|apk|bat)$/.test(e)) return 'app'
  return 'file'
}
export const canShow = (k) => ['image', 'video', 'audio', 'pdf', 'text'].includes(k)
export const canPrint = (name) => /\.(pdf|jpe?g|png|webp|bmp|gif|txt|log|csv|docx?|odt|rtf|xlsx?|ods|pptx?|odp)$/i.test(name)
