<script>
  import { onMount } from 'svelte'
  import { X, ChevronLeft, ChevronRight, Download, Printer, Copy, Out } from './icons.js'
  import { s, t, n, url, KIND, canPrint, copy, why, outside } from './store.svelte.js'
  let { id, it = $bindable(), all } = $props()
  const k = $derived(KIND(it.name)), src = $derived(url(id, it))
  const i = $derived(all.findIndex((x) => x.root === it.root && x.path === it.path))
  let text = $state(''), bad = $state(false), el
  $effect(() => {
    bad = false; text = ''
    if (k !== 'text') return
    const u = src
    // The first part of a huge log is enough to look at.
    fetch(u, { headers: { range: 'bytes=0-524287' } }).then(async (r) => { const b = await r.text(); if (u === src) text = r.ok ? b + (it.size > 524288 ? '\n…' : '') : r.status === 416 ? '' : why('not_found') }).catch(() => (bad = true))
  })
  const step = (d) => { const x = all[i + d]; if (x) it = x }
  function key(e) {
    if (s.dlg) return
    if (e.key === 'Escape') it = null
    else if (e.key === 'ArrowRight' && k !== 'video' && k !== 'audio') step(1)
    else if (e.key === 'ArrowLeft' && k !== 'video' && k !== 'audio') step(-1)
    else return
    e.stopPropagation(); e.preventDefault()
  }
  let sx = 0
  const pdf = navigator.pdfViewerEnabled ?? !/Android|iPhone/.test(navigator.userAgent)
  onMount(() => { el.focus(); const b = () => (it = null); history.pushState({ v: 1 }, ''); window.addEventListener('popstate', b); return () => { window.removeEventListener('popstate', b); if (history.state?.v) history.back() } })
</script>
<svelte:window onkeydowncapture={key} />
<div class="v" role="dialog" aria-modal="true" aria-label={it.name} tabindex="-1" bind:this={el}>
  <header class="row">
    <button class="ico" onclick={() => (it = null)} aria-label={t('বন্ধ করুন', 'Close')}><X size={22} /></button>
    <span class="grow cut">{it.name}</span>
    {#if all.length > 1}<span class="small no">{n(i + 1)} / {n(all.length)}</span>{/if}
    {#if canPrint(it.name)}<button class="ico" title={t('প্রিন্ট করুন', 'Print')} aria-label={t('প্রিন্ট করুন', 'Print')} onclick={() => (s.dlg = { k: 'print', src: { peer: id, root: it.root, path: it.path, name: it.name } })}><Printer size={20} /></button>{/if}
    {#if s.me.owner}<button class="ico" title={t('অন্য প্রোগ্রামে খুলুন', 'Open in another program')} aria-label={t('অন্য প্রোগ্রামে খুলুন', 'Open in another program')} onclick={() => outside(id, it)}><Out size={20} /></button>{/if}
    <button class="btn main" onclick={() => copy(id, [it])}>{#if s.me.owner}<Copy size={17} />{t('কপি করুন', 'Copy')}{:else}<Download size={17} />{t('ডাউনলোড', 'Download')}{/if}</button>
  </header>
  <div class="stage" role="presentation" ontouchstart={(e) => (sx = e.touches.length === 1 ? e.touches[0].clientX : 0)} ontouchend={(e) => { const d = e.changedTouches[0].clientX - sx; if (sx && k === 'image' && Math.abs(d) > 70 && (visualViewport?.scale || 1) < 1.05) step(d < 0 ? 1 : -1) }}>
    {#if bad}<div class="no2"><p>{s.me.owner ? t('এই ফাইলটি এখানে চালানো যাচ্ছে না, তবে কপি না করেই এই ডিভাইসের অন্য প্রোগ্রামে খোলা যাবে।', 'This file does not play here, but another program on this device can open it without a copy.') : t('এই ফাইলটি এখানে দেখানো যাচ্ছে না। ডাউনলোড করে খুলুন।', 'This file cannot be shown here. Download it to open it.')}</p>{#if s.me.owner}<button class="btn main" onclick={() => outside(id, it)}><Out size={18} />{t('অন্য প্রোগ্রামে খুলুন', 'Open in another program')}</button>{/if}</div>
    {:else}{#key src}
      {#if k === 'image'}<img {src} alt={it.name} onerror={() => (bad = true)} />
      {:else if k === 'video'}<!-- svelte-ignore a11y_media_has_caption --><video {src} controls autoplay playsinline onerror={() => (bad = true)}></video>
      {:else if k === 'audio'}<audio {src} controls autoplay onerror={() => (bad = true)}></audio>
      {:else if k === 'pdf'}{#if pdf}<iframe {src} title={it.name}></iframe>{:else}<a class="btn main" href={src} target="_blank" rel="noopener">{t('PDF খুলুন', 'Open the PDF')}</a>{/if}
      {:else}<pre>{text}</pre>{/if}
    {/key}{/if}
  </div>
  {#if i > 0}<button class="nav l" onclick={() => step(-1)} aria-label={t('আগেরটি', 'Previous')}><ChevronLeft size={28} /></button>{/if}
  {#if i >= 0 && i < all.length - 1}<button class="nav rr" onclick={() => step(1)} aria-label={t('পরেরটি', 'Next')}><ChevronRight size={28} /></button>{/if}
</div>
<style>
  .v { position: fixed; inset: 0; z-index: 40; background: #0e1112; color: #f0f0f2; display: flex; flex-direction: column; outline: none }
  header { padding: 8px 12px; gap: 8px; background: #232427 } .ico { color: #cfd1d6 } .ico:hover { background: #3a3c41; color: #fff } .no { color: #b4b6bc }
  .stage { flex: 1; min-height: 0; display: grid; place-items: center; overflow: auto }
  img, video { max-width: 100%; max-height: 100%; object-fit: contain } .stage > img, .stage > video { width: auto; height: auto; max-height: calc(100vh - 58px) } audio { width: min(520px, 90vw) }
  iframe { width: 100%; height: 100%; border: 0; background: #fff }
  pre { width: 100%; height: 100%; margin: 0; padding: 20px 24px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; background: var(--bg); color: var(--ink); font: 14px/1.6 Consolas, 'Nirmala UI', monospace; align-self: stretch }
  p { padding: 24px; text-align: center; max-width: 520px } .no2 { display: flex; flex-direction: column; align-items: center }
  .nav { position: absolute; top: 50%; margin-top: -24px; width: 48px; height: 48px; border-radius: 50%; background: rgba(35, 36, 39, .8); display: grid; place-items: center } .nav:hover { background: #3a3c41 } .l { left: 12px } .rr { right: 12px }
  @media (max-width: 760px) { .nav { display: none } }
</style>
