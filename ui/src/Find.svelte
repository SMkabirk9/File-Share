<script module>
  // Kept while the person looks at a result and comes back.
  const keep = { q: '', hits: [], off: [] }
</script>
<script>
  import { onMount } from 'svelte'
  import { Search, X, FolderOpen, Download, ArrowLeft, Lock } from './icons.js'
  import { s, t, n, size, when, stream, at, q, go, dev, sorted, copy, KIND, canShow, look, api } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  import Kind from './Kind.svelte'
  import Viewer from './Viewer.svelte'
  let { text } = $props()
  let find = $state(''), hits = $state.raw([]), run = $state(0), off = $state.raw([]), show = $state(null), from = $state(''), most = $state(200), el
  let stop, wait
  onMount(() => { find = text || keep.q; if (find === keep.q && keep.hits.length) { hits = keep.hits; off = keep.off } else if (find) start(); el.focus(); return () => { stop?.abort(); clearTimeout(wait) } })
  function type() { clearTimeout(wait); wait = setTimeout(start, 350) }
  async function start() {
    stop?.abort(); clearTimeout(wait)
    const w = find.trim(), c = (stop = new AbortController())
    hits = []; off = []; most = 200; from = ''; keep.q = w; keep.hits = []; keep.off = []
    if (w.length < 1) return (run = 0)
    const v = sorted(), open = v.filter((p) => !p.locked)
    off = v.filter((p) => p.locked).map((p) => ({ id: p.id, name: p.name, lock: true }))
    run = open.length
    // Results from many devices come close together; they are shown a few times a second.
    let buf = [], tm
    const put = () => { tm = 0; if (c === stop) { hits = keep.hits = [...hits, ...buf]; buf = [] } }
    await Promise.all(open.map((p) => stream(at(p.id, `search?root=&path=&q=${q(w)}`), (x) => { buf.push(...x.map((e) => ({ name: e.n, dir: e.d, size: e.s, mtime: e.m, root: e.root, path: e.p, id: p.id }))); tm ||= setTimeout(put, 120) }, c.signal)
      .catch((e) => { if (e.name !== 'AbortError' && c === stop) off = [...off, { id: p.id, name: p.name }] }).finally(() => { if (c === stop) run-- })))
    clearTimeout(tm); put(); if (c === stop) keep.off = off
  }
  const per = $derived.by(() => { const m = new Map(); for (const h of hits) m.set(h.id, (m.get(h.id) || 0) + 1); return m })
  const rows = $derived(from ? hits.filter((h) => h.id === from) : hits)
  const up = (h) => h.path.split('/').slice(0, -1).join('/')
  const open = (h) => (h.dir ? go('d', h.id, h.root, h.path) : look(h.id, h) && (show = h))
</script>
<div class="page"><div class="in">
  <div class="row"><button class="ico" onclick={() => go('home')} aria-label={t('পেছনে', 'Back')}><ArrowLeft size={21} /></button><h1 class="grow">{t('সব ডিভাইসে খুঁজুন', 'Search all devices')}</h1></div>
  <div class="find"><Search size={18} /><input type="search" bind:this={el} bind:value={find} oninput={type} onkeydown={(e) => e.key === 'Enter' && start()} placeholder={t('ফাইল বা ফোল্ডারের নাম', 'File or folder name')} aria-label={t('সব ডিভাইসে খুঁজুন', 'Search all devices')} />{#if find}<button class="ico" onclick={() => { find = ''; start(); el.focus() }} aria-label={t('মুছুন', 'Clear')}><X size={17} /></button>{/if}</div>
  {#if find.trim()}<div class="row wrap chips" role="group" aria-label={t('ডিভাইস', 'Devices')}>
    <button class="ch" class:on={!from} aria-pressed={!from} onclick={() => (from = '')}>{t('সব', 'All')} {n(hits.length)}</button>{#each [...per] as [id, k] (id)}<button class="ch" class:on={from === id} aria-pressed={from === id} onclick={() => (from = id)}>{dev(id)?.name || id} {n(k)}</button>{/each}
    {#if run}<span class="small dim">{t(`${n(run)}টি ডিভাইসে খোঁজা চলছে…`, `Searching ${run} devices…`)}</span>{/if}</div>{/if}
  {#if rows.length}<div class="set">{#each rows.slice(0, most) as h (h.id + h.root + h.path)}<div class="row ht">
      <button class="row grow op" onclick={() => open(h)}><Kind it={h} w={26} /><span class="grow"><span class="cut b">{h.name}</span><span class="small dim cut b"><b>{dev(h.id)?.name}</b>{up(h) ? ` / ${up(h)}` : ''}</span></span><span class="small dim mt">{h.dir ? '' : size(h.size)}<br />{when(h.mtime)}</span></button>
      <button class="ico" onclick={() => go('d', h.id, h.root, up(h))} title={t('যে ফোল্ডারে আছে সেটি খুলুন', 'Open the folder it is in')} aria-label={t(`${h.name} যে ফোল্ডারে আছে সেটি খুলুন`, `Open the folder of ${h.name}`)}><FolderOpen size={19} /></button>
      <button class="ico" onclick={() => copy(h.id, [h])} title={s.me.owner ? t('কপি করুন', 'Copy') : t('ডাউনলোড', 'Download')} aria-label={t(`${h.name} কপি করুন`, `Copy ${h.name}`)}><Download size={19} /></button></div>{/each}
    {#if rows.length > most}<div><button class="btn" onclick={() => (most += 300)}>{t(`আরও ${n(rows.length - most)}টি আছে, দেখান`, `Show more (${rows.length - most})`)}</button></div>{/if}</div>
  {:else if find.trim() && !run}<div class="dim">{t(`“${find}” নামে কিছু পাওয়া যায়নি`, `Nothing named “${find}”`)}</div>{/if}
  {#if off.length && find.trim()}<div class="set">{#each off as p (p.id)}<div class="row"><Lock size={18} /><span class="grow">{p.lock ? t(`“${p.name}” পাসওয়ার্ড দিয়ে বন্ধ, তাই সেখানে খোঁজা হয়নি।`, `“${p.name}” needs a password, so it was not searched.`) : t(`“${p.name}” থেকে উত্তর আসেনি।`, `“${p.name}” did not answer.`)}</span><button class="btn" onclick={() => go('d', p.id)}>{t('খুলুন', 'Open')}</button></div>{/each}</div>{/if}
</div></div>
{#if show}<Viewer id={show.id} bind:it={show} all={rows.filter((h) => h.id === show.id && !h.dir && canShow(KIND(h.name)))} />{/if}
<style>
  .in { max-width: 920px !important; gap: 16px !important } .find .ico { width: 34px; height: 34px } .chips { gap: 8px } .ch { padding: 5px 13px; border-radius: 16px; border: 1px solid var(--line); color: var(--ink-2) } .ch.on { background: var(--tint); color: var(--ink); border-color: var(--edge) }
  .ht { padding: 0 8px 0 0 !important; gap: 2px; content-visibility: auto; contain-intrinsic-size: auto 60px } .op { padding: 10px 8px 10px 18px; text-align: left; min-height: 60px } .op:hover { background: var(--sink) } .b { display: block } .mt { text-align: right; flex: none }
  @media (max-width: 760px) { .op { padding-left: 12px } .mt { display: none } }
</style>
