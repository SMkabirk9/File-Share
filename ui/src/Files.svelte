<script>
  import { ArrowLeft, Search, X, LayoutGrid, List, Download, Printer, Send, FolderPlus, Pencil, Trash2, ChevronRight, Lock, Copy, Check, RefreshCw, Upload, FolderInput, Pin, PinOn, Eye } from './icons.js'
  import { untrack } from 'svelte'
  import { s, t, n, size, when, api, stream, at, q, go, dev, why, fail, toast, tell, copy, pick, send, upload, url, KIND, canShow, canPrint, pin, pinned, look as see } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  import Kind from './Kind.svelte'
  import Thumb from './Thumb.svelte'
  import Viewer from './Viewer.svelte'
  let { id, root, path, narrow } = $props()

  const p = $derived(dev(id))
  const owner = $derived(s.me.owner)
  let items = $state.raw([]), roots = $state.raw([]), err = $state(null), busy = $state(true), sel = $state.raw(new Set()), cur = $state(-1), grid = $state(localStorage.grid === '1'), sort = $state(localStorage.sort || 'n')
  let find = $state(''), hits = $state.raw(null), searching = $state(false), show = $state(null), pw = $state(''), pwErr = $state(''), pwBusy = $state(false)
  let stop, seq = 0

  async function open() {
    const me = ++seq
    busy = true; err = null; sel = new Set(); cur = -1; hits = null; find = ''; stop?.abort()
    try {
      if (!roots.length || !root) roots = (await api(at(id, 'roots'))).map((r) => (r.kind === 'home' ? { ...r, name: t(`ব্যক্তিগত ফোল্ডার (${r.name})`, `Personal folder (${r.name})`) } : r))
      const v = root ? (await api(at(id, `list?root=${q(root)}&path=${q(path)}`))).map((e) => ({ name: e.n, dir: e.d, size: e.s, mtime: e.m, root, path: path ? `${path}/${e.n}` : e.n }))
        : roots.map((r) => ({ name: r.name, dir: r.kind !== 'file', kind: r.kind, size: r.size, free: r.free, root: r.id, path: '' }))
      if (me !== seq) return
      items = v
      if (box) box.scrollTop = 0
    } catch (e) { if (me === seq) { items = []; err = e } }
    if (me === seq) busy = false
  }
  // Another device or folder, or the lock changed: load again.
  let last = ''
  $effect(() => { const k = `${id}|${root}|${path}|${p?.locked}|${!!p}|${p?.mode}`; untrack(() => { if (k === last) return; if (!last.startsWith(id + '|')) roots = []; last = k; open() }) })

  const key = (i) => i.root + '\n' + i.path
  const rows = $derived.by(() => {
    const v = [...(hits || items)]
    if (!root && !hits) return v
    const c = new Intl.Collator(['bn', 'en'], { numeric: true, sensitivity: 'base' })
    const f = { n: (a, b) => c.compare(a.name, b.name), m: (a, b) => b.mtime - a.mtime || c.compare(a.name, b.name), s: (a, b) => b.size - a.size || c.compare(a.name, b.name) }[sort] || (() => 0)
    return v.sort((a, b) => (b.dir ? 1 : 0) - (a.dir ? 1 : 0) || f(a, b))
  })
  const picked = $derived(rows.filter((i) => sel.has(key(i))))
  const total = $derived(picked.reduce((a, i) => a + (i.dir ? 0 : i.size), 0))
  const can = (i) => !['drive', 'usb', 'home'].includes(i.kind)

  // Only the rows on screen exist, so a folder with 100,000 files stays quick.
  let box = $state(), top = $state(0), high = $state(600), wide = $state(800)
  const cols = $derived(grid ? Math.max(2, Math.floor(wide / (narrow ? 112 : 140))) : 1)
  const rh = $derived(grid ? (narrow ? 142 : 158) : narrow || (!root && !hits) ? 62 : 48)
  const from = $derived(Math.max(0, Math.floor(top / rh) - 6) * cols)
  const shown = $derived(rows.slice(from, from + (Math.ceil(high / rh) + 12) * cols))

  const crumbs = $derived.by(() => {
    const r = roots.find((x) => x.id === root), v = [{ n: p?.name || '…', go: ['d', id] }]
    if (root) v.push({ n: r?.name || '…', go: ['d', id, root] })
    let a = ''
    for (const x of path ? path.split('/') : []) { a = a ? `${a}/${x}` : x; v.push({ n: x, go: ['d', id, root, a] }) }
    return v
  })
  function up() { if (crumbs.length > 1) go(...crumbs[crumbs.length - 2].go); else go('home') }

  function enter(i) {
    if (i.dir) return go('d', id, i.root, i.path)
    if (see(id, i)) show = i
    else sel = new Set([key(i)])
  }
  let anchor = -1, held = false
  function flip(i, at) { const v = new Set(sel), k = key(i); if (!can(i)) return; v.has(k) ? v.delete(k) : v.add(k); sel = v; anchor = cur = at }
  function click(e, i, at) {
    if (held) { held = false; return }
    cur = at
    if (e.shiftKey && anchor >= 0) { const [a, b] = [Math.min(anchor, at), Math.max(anchor, at)]; sel = new Set(rows.slice(a, b + 1).filter(can).map(key)); return }
    if (e.ctrlKey || e.metaKey) return flip(i, at)
    if (sel.size && narrow) return flip(i, at)
    if (narrow || i.dir && !can(i)) return enter(i)
    if (e.detail === 0) return enter(i)
    sel = can(i) ? new Set([key(i)]) : new Set(); anchor = at
  }
  let timer
  const hold = (i, at) => { clearTimeout(timer); held = false; timer = setTimeout(() => { held = true; flip(i, at); navigator.vibrate?.(15) }, 450) }
  const drop = () => clearTimeout(timer)

  function keys(e) {
    if (s.dlg || show || /INPUT|TEXTAREA|SELECT/.test(e.target.tagName)) return
    if ((e.ctrlKey || e.metaKey) && e.key === 'a') { e.preventDefault(); sel = new Set(rows.filter(can).map(key)); return }
    if ((e.ctrlKey || e.metaKey) && e.key === 'c' && picked.length && !getSelection().toString()) return void clip()
    if ((e.ctrlKey || e.metaKey) && e.key === 'v' && owner && !s.me.phone && p?.receive !== 'off') return void paste()
    if ((e.ctrlKey || e.metaKey) && e.key === 'f') { e.preventDefault(); box?.parentElement.querySelector('input[type=search]')?.focus(); return }
    const step = { ArrowDown: cols, ArrowUp: -cols, ArrowRight: grid ? 1 : 0, ArrowLeft: grid ? -1 : 0, PageDown: 10 * cols, PageUp: -10 * cols }[e.key]
    if (step && rows.length) {
      e.preventDefault()
      cur = Math.max(0, Math.min(rows.length - 1, cur < 0 ? 0 : cur + step))
      if (can(rows[cur])) { sel = e.shiftKey ? new Set([...sel, key(rows[cur])]) : new Set([key(rows[cur])]); anchor = cur }
      const y = Math.floor(cur / cols) * rh
      if (y < box.scrollTop) box.scrollTop = y; else if (y + rh > box.scrollTop + high) box.scrollTop = y + rh - high
    } else if (e.key === 'Enter' && cur >= 0 && rows[cur] && !/BUTTON|A/.test(e.target.tagName)) enter(rows[cur])
    else if (e.key === 'Backspace') up()
    else if (e.key === 'Escape') { if (sel.size) sel = new Set(); else if (hits) endFind() }
    else if (e.key === 'Delete' && p?.write && picked.length) s.dlg = { k: 'delete', id, items: picked, then: open }
    else if (e.key === 'F2' && p?.write && picked.length === 1) s.dlg = { k: 'rename', id, it: picked[0], then: open }
  }

  let wait
  function type() { clearTimeout(wait); wait = setTimeout(look, 300) }
  function endFind() { find = ''; hits = null; stop?.abort(); searching = false }
  async function look() {
    stop?.abort()
    if (!find.trim()) return endFind()
    const c = (stop = new AbortController())
    hits = []; searching = true; sel = new Set(); cur = -1
    try { await stream(at(id, `search?root=${q(root)}&path=${q(path)}&q=${q(find.trim())}`), (v) => { if (c === stop) hits = [...hits, ...v.map((e) => ({ name: e.n, dir: e.d, size: e.s, mtime: e.m, root: e.root, path: e.p, where: e.p.split('/').slice(0, -1).join(' / ') }))] }, c.signal) } catch (e) { if (e.name !== 'AbortError') fail(e) }
    if (c === stop) searching = false
  }

  async function login(e) {
    e.preventDefault()
    pwBusy = true; pwErr = ''
    try { await api(at(id, 'auth'), { password: pw }); pw = ''; if (p) p.locked = false; last = ''; roots = []; await open() } catch (x) { pwErr = why(x) }
    pwBusy = false
  }
  /** Ctrl+C: the files wait on the clipboard until they are pasted in any folder of this PC. */
  async function clip() {
    const v = picked
    if (!owner || s.me.phone) return copy(id, v)
    const m = new Map(); for (const i of v) { const a = m.get(i.root) || { root: i.root, items: [], names: [] }; a.items.push(i.path); a.names.push(i.name); m.set(i.root, a) }
    try { await api('/local/clip', { peer: id, parts: [...m.values()] }); sel = new Set(); toast(t('কপি হয়েছে। এখন যেকোনো ফোল্ডারে গিয়ে পেস্ট করুন (Ctrl+V)।', 'Copied. Now paste in any folder (Ctrl+V).'), { stay: 7000 }) } catch (e) { if (e.code === 'no_clip') copy(id, v); else fail(e) }
  }
  async function paste() {
    const v = await api('/local/clip').catch(() => [])
    if (v.length) send(id, v, p?.write && root ? { root, path } : {})
  }
  async function copyTo() { const d = await pick('folder'); if (d[0]) take(d[0].path) }
  // The bar at the bottom has done its work once the copy runs.
  function take(dest) { copy(id, picked, dest); sel = new Set() }
  async function sendHere() { const v = await pick('send'); if (v.length) send(id, v.map((x) => x.path), { root, path }) }
  function putHere(e) { const v = [...e.target.files]; e.target.value = ''; if (v.length) upload(id, v, { root, path }) }
  const locked = $derived(err?.code === 'password' || (p?.locked && !busy && err))
</script>
<svelte:window onkeydown={keys} />
<div class="files">
  <header>
    <div class="row top">
      <button class="ico" onclick={up} aria-label={t('পেছনে', 'Back')}><ArrowLeft size={21} /></button>
      {#if narrow}<h2 class="grow cut">{crumbs[crumbs.length - 1].n}</h2>
      {:else}<div class="crumbs grow">
        {#each crumbs as c, i}{#if i}<ChevronRight size={15} />{/if}<button class="cut" class:last={i === crumbs.length - 1} onclick={() => go(...c.go)}>{#if !i && p}<Glyph {p} w={26} />{/if}<span class="cut">{c.n}</span></button>{/each}
      </div>{/if}
      {#if owner && (p || root)}{@const x = root ? crumbs[crumbs.length - 1].n : p.name}<button class="ico" aria-pressed={!!pinned(id, root, path)} title={pinned(id, root, path) ? t('পিন খুলুন', 'Unpin') : root ? t('এই ফোল্ডার পিন করুন', 'Pin this folder') : t('এই ডিভাইস পিন করুন', 'Pin this device')} aria-label={pinned(id, root, path) ? t(`${x} পিন খুলুন`, `Unpin ${x}`) : t(`${x} পিন করুন`, `Pin ${x}`)} onclick={() => pin(id, root, path, x)}>{#if pinned(id, root, path)}<PinOn size={20} />{:else}<Pin size={20} />{/if}</button>{/if}
      <button class="btn" disabled={!p || p.receive === 'off'} onclick={() => (s.dlg = { k: 'send', id })}><Send size={17} />{#if !narrow}{t('এই ডিভাইসে পাঠান', 'Send to this device')}{:else}{t('পাঠান', 'Send')}{/if}</button>
    </div>
    {#if !locked && !(err && !items.length)}
      <div class="row tools">
        <label class="find grow"><Search size={18} /><input type="search" placeholder={root ? t('এই ফোল্ডারে খুঁজুন', 'Search this folder') : t('এই ডিভাইসে খুঁজুন', 'Search this device')} bind:value={find} oninput={type} onkeydown={(e) => e.key === 'Escape' && endFind()} />{#if find}<button class="cl" onclick={endFind} aria-label={t('খোঁজা বন্ধ করুন', 'Clear search')}><X size={17} /></button>{/if}</label>
        {#if root || hits}
          <select class="srt" bind:value={sort} onchange={() => (localStorage.sort = sort)} aria-label={t('সাজান', 'Sort')}><option value="n">{t('নাম', 'Name')}</option><option value="m">{t('নতুন আগে', 'Newest first')}</option><option value="s">{t('বড় আগে', 'Largest first')}</option></select>
          <button class="ico" onclick={() => { grid = !grid; localStorage.grid = grid ? '1' : '0' }} aria-label={grid ? t('তালিকা', 'List') : t('ছবিসহ', 'Thumbnails')} title={grid ? t('তালিকা', 'List') : t('ছবিসহ', 'Thumbnails')}>{#if grid}<List size={20} />{:else}<LayoutGrid size={20} />{/if}</button>
        {/if}
        {#if !narrow}<button class="ico" onclick={() => { last = ''; roots = []; open() }} aria-label={t('আবার লোড করুন', 'Reload')} title={t('আবার লোড করুন', 'Reload')}><RefreshCw size={19} /></button>{/if}
        {#if p?.write && root}
          {#if !narrow}<button class="ico" onclick={() => (s.dlg = { k: 'mkdir', id, root, path, then: open })} aria-label={t('নতুন ফোল্ডার', 'New folder')} title={t('নতুন ফোল্ডার', 'New folder')}><FolderPlus size={20} /></button>{/if}
          {#if owner}<button class="ico" onclick={sendHere} aria-label={t('এই ফোল্ডারে ফাইল রাখুন', 'Put files in this folder')} title={t('এই ফোল্ডারে ফাইল রাখুন', 'Put files in this folder')}><Upload size={20} /></button>
          {:else}<label class="ico" title={t('এই ফোল্ডারে ফাইল রাখুন', 'Put files in this folder')}><Upload size={20} /><input type="file" multiple hidden onchange={putHere} /></label>{/if}
        {/if}
      </div>
    {/if}
  </header>

  {#if locked}
    <form class="state" onsubmit={login}>
      <Glyph p={{ os: 'windows', mode: 'password', locked: true }} w={88} />
      <h2>{t(`“${p?.name || ''}” পাসওয়ার্ড দিয়ে সুরক্ষিত`, `“${p?.name || ''}” is protected by a password`)}</h2>
      <p class="dim">{t('পাসওয়ার্ডটি এই পিসির মালিকের কাছ থেকে নিন। একবার দিলে ৩০ দিন আর লাগবে না।', 'Ask the owner of this PC for it. Once entered it is remembered for 30 days.')}</p>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" type="password" bind:value={pw} autofocus autocomplete="current-password" aria-label={t('পাসওয়ার্ড', 'Password')} placeholder={t('পাসওয়ার্ড', 'Password')} />
      {#if pwErr}<p class="bad" role="alert">{pwErr}</p>{/if}
      <button class="btn main" disabled={!pw || pwBusy}><Lock size={17} />{t('খুলুন', 'Open')}</button>
    </form>
  {:else if err}
    <div class="state"><h2>{why(err)}</h2><button class="btn" onclick={open}>{t('আবার চেষ্টা করুন', 'Try again')}</button></div>
  {:else}
    {#if !narrow && !grid && (root || hits) && rows.length}<div class="r head"><span></span><span></span><span>{t('নাম', 'Name')}</span><span>{t('বদলেছে', 'Changed')}</span><span class="sz">{t('আকার', 'Size')}</span></div>{/if}
    <div class="scroll" bind:this={box} bind:clientHeight={high} bind:clientWidth={wide} onscroll={() => (top = box.scrollTop)} class:grid role="listbox" aria-multiselectable="true" aria-label={t('ফাইল', 'Files')} tabindex="-1">
      <div style:height="{Math.ceil(rows.length / cols) * rh}px" class="all"><div class="win" style:transform="translateY({(from / cols) * rh}px)" style:--c={cols}>
        {#each shown as i, x (key(i))}
          {@const k = from + x}
          {@const on = sel.has(key(i))}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class={grid ? 'g' : 'r'} class:on class:cur={k === cur} style:height="{rh}px" role="option" aria-selected={on} tabindex="-1"
            onclick={(e) => click(e, i, k)} ondblclick={() => !narrow && enter(i)} onkeydown={() => {}} ontouchstart={() => hold(i, k)} ontouchend={drop} ontouchmove={drop} oncontextmenu={(e) => { if (narrow) e.preventDefault() }}>
            {#if can(i)}<button class="ck" class:on aria-label={t(`${i.name} বাছাই করুন`, `Select ${i.name}`)} aria-pressed={on} onclick={(e) => { e.stopPropagation(); flip(i, k) }} ondblclick={(e) => e.stopPropagation()}>{#if on}<Check size={14} />{/if}</button>{:else}<span class="ck no"></span>{/if}
            {#if grid && !i.dir && ['image', 'video'].includes(KIND(i.name))}<Thumb {id} it={i} />{:else}<span class="ic"><Kind it={i} w={grid ? 52 : 25} /></span>{/if}
            <span class="nm"><span class="cut2">{i.name}</span>
              {#if i.where}<span class="small dim cut">{i.where}</span>
              {:else if i.kind === 'drive' || i.kind === 'usb'}<span class="use"><span class="bar"><i style:width="{100 - (i.free / i.size) * 100}%"></i></span><span class="small dim">{t(`${size(i.free)} খালি, মোট ${size(i.size)}`, `${size(i.free)} free of ${size(i.size)}`)}</span></span>
              {:else if i.kind === 'home'}<span class="small dim">{t('ডেস্কটপ, ডকুমেন্ট, ডাউনলোড, ছবি', 'Desktop, documents, downloads, pictures')}</span>
              {:else if narrow && !grid && root}<span class="small dim cut">{i.dir ? when(i.mtime) : `${size(i.size)}, ${when(i.mtime)}`}</span>{/if}</span>
            {#if !narrow && !grid && (root || hits)}<span class="small dim">{when(i.mtime)}</span><span class="small dim sz">{i.dir ? '' : size(i.size)}</span>{/if}
          </div>
        {/each}
      </div></div>
      {#if !rows.length}<div class="state in">
        {#if busy || searching}<p class="dim">{searching ? t('খোঁজা হচ্ছে…', 'Searching…') : t('খোলা হচ্ছে…', 'Opening…')}</p>
        {:else if hits}<h2>{t(`“${find}” নামে কিছু পাওয়া যায়নি`, `Nothing named “${find}”`)}</h2>
        {:else if root}<h2>{t('ফোল্ডারটি খালি', 'This folder is empty')}</h2>
        {:else}<h2>{t('এই ডিভাইস এখনো কিছু শেয়ার করেনি', 'This device shares nothing yet')}</h2><p class="dim">{t('এর মালিক “আমার শেয়ার” পাতায় ফোল্ডার যোগ করলে এখানে দেখা যাবে।', 'What its owner adds under “My shares” appears here.')}</p>{/if}
      </div>{/if}
    </div>
    {#if searching && rows.length}<div class="note small">{t(`খোঁজা হচ্ছে, এ পর্যন্ত ${n(rows.length)}টি`, `Searching, ${rows.length} so far`)}</div>{/if}
  {/if}
  {#if picked.length}
    <div class="act">
      <button class="ico" onclick={() => (sel = new Set())} aria-label={t('বাছাই বাতিল', 'Clear selection')}><X size={20} /></button>
      <span class="grow cut cnt">{narrow ? t(`${n(picked.length)}টি`, n(picked.length)) : t(`${n(picked.length)}টি বাছাই`, `${picked.length} selected`)}{total && !narrow ? ` (${size(total)})` : ''}</span>
      {#if p?.write && root}
        {#if picked.length === 1}<button class="ico" title={t('নাম বদলান', 'Rename')} aria-label={t('নাম বদলান', 'Rename')} onclick={() => (s.dlg = { k: 'rename', id, it: picked[0], then: open })}><Pencil size={19} /></button>{/if}
        <button class="ico" title={t('মুছুন', 'Delete')} aria-label={t('মুছুন', 'Delete')} onclick={() => (s.dlg = { k: 'delete', id, items: picked, then: open })}><Trash2 size={19} /></button>
      {/if}
      {#if picked.length === 1 && !picked[0].dir && (owner ? KIND(picked[0].name) !== 'app' : canShow(KIND(picked[0].name)))}<button class={narrow ? 'ico' : 'btn'} title={t('কপি না করেই খুলুন', 'Open without copying')} aria-label={t('খুলে দেখুন', 'Open')} onclick={() => enter(picked[0])}><Eye size={18} />{#if !narrow}{t('খুলে দেখুন', 'Open')}{/if}</button>{/if}
      {#if picked.length === 1 && !picked[0].dir && canPrint(picked[0].name)}<button class={narrow ? 'ico' : 'btn'} aria-label={t('প্রিন্ট করুন', 'Print')} onclick={() => (s.dlg = { k: 'print', src: { peer: id, root: picked[0].root, path: picked[0].path, name: picked[0].name } })}><Printer size={18} />{#if !narrow}{t('প্রিন্ট করুন', 'Print')}{/if}</button>{/if}
      {#if owner && !s.me.phone}<button class={narrow ? 'ico' : 'btn'} title={t('কপি করে যেকোনো ফোল্ডারে পেস্ট করুন (Ctrl+C)', 'Copy, then paste in any folder (Ctrl+C)')} aria-label={t('কপি', 'Copy')} onclick={clip}><Copy size={18} />{#if !narrow}{t('কপি', 'Copy')}{/if}</button>
        <button class={narrow ? 'ico' : 'btn'} title={t('কোথায় কপি হবে বেছে নিন', 'Choose where to copy')} aria-label={t('জায়গা বেছে কপি', 'Copy to…')} onclick={copyTo}><FolderInput size={18} />{#if !narrow}{t('জায়গা বেছে কপি', 'Copy to…')}{/if}</button>{/if}
      <button class="btn main" onclick={() => take()}>{#if owner}<Download size={17} />{s.me.phone ? t('ফোনে কপি করুন', 'Copy to phone') : narrow ? t('কপি করুন', 'Copy') : t('এই পিসিতে কপি করুন', 'Copy to this PC')}{:else}<Download size={17} />{t('ডাউনলোড করুন', 'Download')}{/if}</button>
    </div>
  {/if}
</div>
{#if show}<Viewer {id} bind:it={show} all={rows.filter((r) => !r.dir && canShow(KIND(r.name)))} />{/if}

<style>
  .files { height: 100%; display: flex; flex-direction: column; background: var(--files) }
  header { padding: 12px 20px 10px; border-bottom: 1px solid var(--line); display: flex; flex-direction: column; gap: 10px }
  .top { gap: 8px } .tools { gap: 6px }
  .crumbs { display: flex; align-items: center; gap: 2px; color: var(--ink-3); overflow: hidden }
  .crumbs button { display: flex; align-items: center; gap: 8px; padding: 5px 7px; border-radius: 8px; color: var(--ink-2); flex-shrink: 1; max-width: 300px; min-width: 34px } .crumbs button:hover { background: var(--sink) } .crumbs .last { color: var(--ink); font-weight: 600; flex-shrink: .3 }
  .cl { padding: 6px }
  .srt { height: 42px; border-radius: 10px; border: 1px solid var(--line); background: var(--panel); padding: 0 8px; max-width: 130px }
  .scroll { flex: 1; overflow: auto; min-height: 0; outline: none; position: relative; overscroll-behavior: contain }
  .all { position: relative } .win { position: absolute; inset: 0 0 auto 0 }
  .r { display: grid; grid-template-columns: 22px 30px minmax(0, 1fr) 130px 90px; gap: 12px; align-items: center; padding: 0 24px; cursor: default; user-select: none; -webkit-user-select: none }
  .r:not(.head):hover { background: var(--sink) } .r.on, .g.on { background: var(--tint) !important } .cur { box-shadow: inset 0 0 0 1px var(--edge) }
  .head { height: 32px; font-size: 13px; color: var(--ink-2); border-bottom: 1px solid var(--line) }
  .sz { text-align: right } .ic { display: grid; place-items: center }
  .nm { min-width: 0; display: flex; flex-direction: column } .r .cut2 { overflow: hidden; text-overflow: ellipsis; white-space: nowrap } .r .nm { line-height: 1.35 }
  .use { display: flex; align-items: center; gap: 10px } .use .bar { width: 120px }
  .grid .win { display: grid; grid-template-columns: repeat(var(--c), minmax(0, 1fr)); padding: 0 12px }
  .g { position: relative; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; padding: 8px; border-radius: 12px; text-align: center; user-select: none; -webkit-user-select: none } .g:hover { background: var(--sink) }
  .g .ck { position: absolute; top: 10px; left: 10px; opacity: 0 } .g:hover .ck, .g .ck.on, .g .ck:focus-visible { opacity: 1 }
  .g .ic { height: 90px; display: grid; place-items: center }
  .g .nm { width: 100% } .g .cut2 { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: 13px; line-height: 1.3; overflow-wrap: anywhere }
  .state { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; padding: 30px 24px; text-align: center; } .state .field { max-width: 300px; text-align: center; font-size: 18px } .state p { max-width: 440px } .state.in { position: absolute; inset: 0; pointer-events: none }
  .act { display: flex; align-items: center; gap: 8px; padding: 10px 20px; border-top: 1px solid var(--line); background: var(--panel);  }
  .cnt { min-width: 34px }
  .note { padding: 6px 24px; background: var(--sink); color: var(--ink-2) }
  @media (max-width: 760px) {
    header { padding: 8px 10px } .r { grid-template-columns: 24px 30px minmax(0, 1fr); padding: 0 14px } .act { padding: 8px 10px calc(8px + env(safe-area-inset-bottom)) } .ck { width: 22px; height: 22px } .use .bar { width: 70px } .srt { max-width: 92px } .g .ck { opacity: 1 }
  }
</style>
