<script>
  import { onMount } from 'svelte'
  import { Stop, History, Eye, Check, X } from './icons.js'
  import { s, t, n, size, when, left, dev, go, api, tell, toast, load } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  import Kind from './Kind.svelte'
  let now = $state(Date.now() / 1000)
  onMount(() => { load('live'); const i = setInterval(() => (now = Date.now() / 1000), 1000); return () => clearInterval(i) })
  const groups = $derived.by(() => { const m = new Map(); for (const r of s.live.now) { const k = r.from + r.who, g = m.get(k) || { k, from: r.from, who: r.who, rows: [], speed: 0 }; g.rows.push(r); g.speed += r.speed; m.set(k, g) } return [...m.values()].sort((a, b) => a.who.localeCompare(b.who, undefined, { numeric: true })) })
  const all = $derived(groups.reduce((a, g) => a + g.speed, 0))
  const act = (r) => r.what === 'view' ? t('খুলে দেখছে', 'Viewing') : r.what === 'zip' ? t('একসাথে ডাউনলোড করছে', 'Downloading together') : t('কপি করছে', 'Copying')
  const ran = (a) => { a = Math.max(0, Math.round(a)); return a < 60 ? t(`${n(a)} সেকেন্ড`, `${a} s`) : a < 3600 ? t(`${n(Math.floor(a / 60))} মিনিট ${n(a % 60)} সেকেন্ড`, `${Math.floor(a / 60)} min ${a % 60} s`) : t(`${n(Math.floor(a / 3600))} ঘণ্টা ${n(Math.floor(a / 60) % 60)} মিনিট`, `${Math.floor(a / 3600)} h ${Math.floor(a / 60) % 60} min`) }
  const pct = (r) => (r.size ? Math.min(100, Math.floor((r.got / r.size) * 100)) : 0)
  const stop = (g) => tell(api('/local/live', { from: g.from, who: g.who }).then(() => toast(t(`${g.who}-এর কপি থামানো হয়েছে`, `Stopped ${g.who}`), dev(g.from) ? { stay: 12000, act: t('ব্লকও করুন', 'Block it too'), run: () => tell(api('/local/people', { id: g.from, name: g.who, what: 'block' })) } : {})))
</script>
<div class="page"><div class="in">
  <div class="row wrap"><div class="grow"><h1>{t('লাইভ', 'Live')}</h1><p class="dim" aria-live="off">{groups.length ? t(`${n(groups.length)}টি ডিভাইস এখন এই ${s.st.phone ? 'ফোনের' : 'পিসির'} ফাইল নিচ্ছে বা দেখছে`, `${groups.length} devices are using files of this ${s.st.phone ? 'phone' : 'PC'}`) + (all ? t(`, মোট গতি ${size(all)}/s`, `, ${size(all)}/s in all`) : '') : t('কে কোন ফাইল নিচ্ছে বা দেখছে, এই মুহূর্তের হিসাব', 'Who is copying or viewing what, right now')}</p></div>
    <button class="btn" onclick={() => go('history')}><History size={18} />{t('ইতিহাস', 'History')}</button></div>
  {#each groups as g (g.k)}{@const p = dev(g.from)}
    <section class="set">
      <div class="row wrap hd"><Glyph p={p || { os: 'android', mode: 'limited' }} w={38} /><div class="grow"><b class="cut">{g.who}</b><div class="small dim">{p ? '' : t('ব্রাউজার থেকে, ', 'From a browser, ')}{t(`${n(g.rows.length)}টি ফাইল`, g.rows.length === 1 ? '1 file' : `${g.rows.length} files`)}{g.speed ? `, ${size(g.speed)}/s` : ''}</div></div>
        <button class="btn" onclick={() => stop(g)} aria-label={t(`${g.who}-কে থামান`, `Stop ${g.who}`)}><Stop size={18} />{t('থামান', 'Stop')}</button></div>
      {#each g.rows as r (r.id)}<div class="row lv">
        <Kind it={{ name: r.item, dir: r.what === 'zip' }} w={26} />
        <div class="grow"><div class="row ln"><span class="cut nm">{r.item}</span><span class="pc">{r.what === 'copy' && r.size ? `${n(pct(r))}%` : ''}</span></div>
          {#if r.what === 'copy' && r.size}<div class="bar" role="progressbar" aria-label={r.item} aria-valuenow={pct(r)} aria-valuemin="0" aria-valuemax="100"><i style:width="{pct(r)}%"></i></div>{/if}
          <div class="small ln2"><span>{act(r)}</span><span class="dim">{r.what === 'copy' && r.size ? `${size(r.got)} / ${size(r.size)}` : r.what === 'zip' ? size(r.got) : size(r.size)}</span>{#if r.speed}<span class="dim">{size(r.speed)}/s</span>{#if r.what === 'copy' && r.size > r.got}<span class="dim">{left((r.size - r.got) / r.speed)}</span>{/if}{/if}<span class="dim">{t(`শুরু ${when(r.at, true)}, চলছে ${ran(now - r.at)}`, `Started ${when(r.at, true)}, ${ran(now - r.at)} so far`)}</span></div>
          {#if r.path && !r.path.includes('://')}<div class="small dim path">{r.path}</div>{/if}</div>
      </div>{/each}
    </section>
  {:else}<div class="none"><h2>{t('এখন কেউ কোনো ফাইল নিচ্ছে না', 'Nobody is using a file now')}</h2><p class="dim">{t('কেউ আপনার কোনো ফাইল খুললে বা কপি করলে সঙ্গে সঙ্গে এখানে ডিভাইসের নাম, ফাইল, গতি আর কতটুকু হয়েছে দেখা যাবে।', 'The moment someone opens or copies a file of yours, the device, the file, the speed and the progress appear here.')}</p></div>{/each}
  {#if s.live.count > s.live.now.length}<p class="dim">{t(`আরও ${n(s.live.count - s.live.now.length)}টি ফাইল চলছে`, `${s.live.count - s.live.now.length} more files are running`)}</p>{/if}
  {#if s.live.old.length}<section class="sect"><h2>{t('এইমাত্র শেষ হয়েছে', 'Just finished')}</h2><div class="set old">
    {#each s.live.old as r (r.id + r.end)}<div class="row"><span class="st" class:cut2={r.state === 'cut'}>{#if r.state === 'cut'}<X size={18} />{:else if r.what === 'view'}<Eye size={18} />{:else}<Check size={16} />{/if}</span><div class="grow"><div class="cut">{r.item}</div><div class="small dim">{r.who}, {r.state === 'cut' ? t(`পুরোটা নেয়নি (${size(r.got)})`, `not completed (${size(r.got)})`) : r.what === 'view' ? t('দেখেছে', 'viewed') : t(`কপি করেছে, ${size(r.size || r.got)}`, `copied, ${size(r.size || r.got)}`)}, {t(`${ran(r.end - r.at)} লেগেছে`, `took ${ran(r.end - r.at)}`)}</div></div><span class="small dim">{when(r.end, true)}</span></div>{/each}
  </div></section>{/if}
</div></div>
<style>
  h1 { margin-bottom: 2px } .hd { background: var(--sink); border-radius: 11px 11px 0 0 } .lv { align-items: flex-start } .ln { gap: 12px } .ln .nm { flex: 1; font-weight: 600 } .pc { font-weight: 600; font-variant-numeric: tabular-nums } .bar { margin: 5px 0 6px }
  .ln2 { display: flex; flex-wrap: wrap; gap: 2px 16px; font-variant-numeric: tabular-nums } .path { overflow-wrap: anywhere; margin-top: 2px }
  .old > * { padding-top: 10px; padding-bottom: 10px } .st { width: 32px; height: 32px; border-radius: 9px; background: var(--sink); color: var(--accent); display: grid; place-items: center; flex: none } .cut2 { color: var(--ink-3) }
  .none { padding: 34px 28px; border: 1px dashed var(--ink-3); border-radius: 14px; background: var(--panel); display: flex; flex-direction: column; gap: 8px }
</style>
