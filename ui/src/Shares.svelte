<script>
  import { FolderPlus, FilePlus, X, Search, Check, People, User, Clock } from './icons.js'
  import { s, t, n, size, when, api, tell, pick, toast, fail } from './store.svelte.js'
  import Kind from './Kind.svelte'
  const st = $derived(s.st)
  let find = $state(''), sel = $state.raw(new Set()), gone = $state.raw(new Set())
  const many = $derived(st.shares.length > 7)
  const rows = $derived(find.trim() && many ? st.shares.filter((x) => (x.name + ' ' + x.path).toLowerCase().includes(find.trim().toLowerCase())) : st.shares)
  const picked = $derived(st.shares.filter((x) => sel.has(x.id))), lost = $derived(st.shares.filter((x) => gone.has(x.id)))
  const all = $derived(rows.length && rows.every((x) => sel.has(x.id)))
  // Files that were moved or deleted since stay on the list, so they are marked.
  let now = $state(Date.now() / 1000)
  $effect(() => { const i = setInterval(() => (now = Date.now() / 1000), 15000); return () => clearInterval(i) })
  $effect(() => { st; now = Date.now() / 1000 })
  let seen = ''
  $effect(() => {
    const v = st.shares, k = v.map((x) => x.id).join()
    if (k === seen) return
    seen = k
    api('/local/there', { paths: v.map((x) => x.path) }).then((r) => (gone = new Set(v.filter((_, i) => !r[i]).map((x) => x.id))), () => {})
  })
  async function add(kind) { const v = await pick(kind); const paths = v.map((x) => x.path); if (!v.length) return; if (st.mode === 'unset') tell(api('/local/share', { items: paths })); else s.dlg = { k: 'share', paths, names: v.map((x) => x.name) } }
  const flip = (id) => { const v = new Set(sel); v.has(id) ? v.delete(id) : v.add(id); sel = v }
  async function drop(v) {
    try {
      const back = await api('/local/share', { ids: v.map((x) => x.id) }, 'DELETE')
      sel = new Set()
      toast(back.length === 1 ? t(`“${back[0].name}” আর শেয়ার হচ্ছে না`, `“${back[0].name}” is no longer shared`) : t(`${n(back.length)}টি জিনিস আর শেয়ার হচ্ছে না`, `${back.length} items are no longer shared`), { stay: 12000, act: t('ফিরিয়ে আনুন', 'Undo'), run: () => tell(api('/local/share', { back })) })
    } catch (e) { fail(e) }
  }
</script>
<div class="set">
  {#if many}<div class="row wrap tools">
    <button class="ck" class:on={all} role="checkbox" aria-checked={!!all} aria-label={t('সব বাছাই করুন', 'Select all')} onclick={() => (sel = all ? new Set() : new Set(rows.map((x) => x.id)))}>{#if all}<Check size={14} />{/if}</button>
    <div class="find grow"><Search size={18} /><input type="search" bind:value={find} placeholder={t(`${n(st.shares.length)}টি শেয়ারের মধ্যে খুঁজুন`, `Search ${st.shares.length} shared items`)} aria-label={t('শেয়ারের মধ্যে খুঁজুন', 'Search shared items')} /></div>
  </div>{/if}
  {#if picked.length}<div class="row wrap now"><b class="grow">{t(`${n(picked.length)}টি বাছাই`, `${picked.length} selected`)}</b><button class="btn" onclick={() => (sel = new Set())}>{t('বাছাই বাতিল', 'Clear selection')}</button><button class="btn" onclick={() => (s.dlg = { k: 'aud', items: picked, then: () => (sel = new Set()) })}>{t('কে ও কতক্ষণ বদলান', 'Change who and how long')}</button><button class="btn main" onclick={() => drop(picked)}>{t('শেয়ার থেকে বাদ দিন', 'Stop sharing')}</button></div>
  {:else if lost.length}<div class="row wrap now"><span class="grow">{t(`${n(lost.length)}টি জিনিস আর আগের জায়গায় নেই।`, `${lost.length} items are no longer where they were.`)}</span><button class="btn" onclick={() => drop(lost)}>{t('এগুলো বাদ দিন', 'Remove them')}</button></div>{/if}
  {#if st.shares.length}<div class="rows" class:many>
    {#each rows as x (x.id)}<div class="row one" class:off={gone.has(x.id) || (x.until && x.until <= now)}>
      <button class="ck" class:on={sel.has(x.id)} role="checkbox" aria-checked={sel.has(x.id)} aria-label={t(`${x.name} বাছাই করুন`, `Select ${x.name}`)} onclick={() => flip(x.id)}>{#if sel.has(x.id)}<Check size={14} />{/if}</button>
      <Kind it={{ name: x.name, dir: x.dir }} /><div class="grow"><div class="cut">{x.name}</div>{#if gone.has(x.id)}<div class="small bad">{t('আর এই জায়গায় নেই', 'No longer there')}</div>{:else if !x.path.includes('://')}<div class="small dim cut">{x.path}</div>{/if}{#if x.until}<div class="small tm" class:ended={x.until <= now}><Clock size={14} />{x.until <= now ? t('সময় শেষ, এখন কেউ দেখতে পাচ্ছে না', 'Time is up, nobody sees it now') : t(`${when(x.until)} পর্যন্ত`, `Until ${when(x.until)}`)}{#if x.until <= now}<button onclick={() => (s.dlg = { k: 'aud', items: [x] })}>{t('আবার চালু করুন', 'Share again')}</button>{/if}</div>{/if}</div>
      {#if st.mode !== 'unset'}<button class="aud small" title={x.only?.map((k) => k.name).join(', ') || null} aria-label={t(`${x.name} কে পাবে, বদলান`, `Change who gets ${x.name}`)} onclick={() => (s.dlg = { k: 'aud', items: [x] })}>{#if x.only}<User size={16} /><span class="cut">{x.only.length === 1 ? x.only[0].name : t(`${n(x.only.length)}টি ডিভাইস`, `${x.only.length} devices`)}</span>{:else}<People size={16} />{t('সবাই', 'Everyone')}{/if}</button>{/if}
      <button class="ico" onclick={() => drop([x])} aria-label={t(`${x.name} শেয়ার বন্ধ করুন`, `Stop sharing ${x.name}`)} title={t('শেয়ার বন্ধ করুন', 'Stop sharing')}><X size={19} /></button></div>{:else}<div class="dim one">{t('এই নামে কিছু নেই।', 'Nothing with that name.')}</div>{/each}
  </div>{/if}
  {#if !st.phone && st.mode !== 'open' && st.mode !== 'password'}{#each st.drives as d (d.serial)}<div class="row"><Kind it={{ name: d.name, kind: d.usb ? 'usb' : 'drive', dir: true }} /><div class="grow"><div class="cut">{d.name}</div><div class="small dim">{d.usb ? t('USB ড্রাইভ, ', 'USB drive, ') : t('পিসির ড্রাইভ, ', 'Drive of this PC, ')}{size(d.size)}</div></div><button class="sw" role="switch" aria-checked={d.shared} aria-label={t(`${d.name} শেয়ার করুন`, `Share ${d.name}`)} onclick={() => tell(api('/local/usb', { serial: d.serial, on: !d.shared, forget: d.shared }))}></button></div>{/each}{/if}
  <div class="row wrap"><button class="btn" onclick={() => add('folder')}><FolderPlus size={18} />{t('ফোল্ডার যোগ করুন', 'Add a folder')}</button><button class="btn" onclick={() => add('files')}><FilePlus size={18} />{st.phone ? t('ছবি, ভিডিও বা ফাইল যোগ করুন', 'Add photos, videos or files') : t('ফাইল যোগ করুন', 'Add files')}</button>
    {#if st.shares.length > 1}<span class="grow"></span><button class="btn" onclick={() => (s.dlg = { k: 'empty', n: st.shares.length, then: () => drop(st.shares) })}>{t('তালিকা খালি করুন', 'Clear the list')}</button>{/if}</div>
</div>
<style>
  .tm { display: flex; align-items: center; gap: 5px; color: var(--ink-2) } .ended { color: var(--amber-ink) } .tm button { color: var(--accent); font-weight: 600; padding: 2px 6px }
  .rows { padding: 0 } .rows.many { max-height: 420px; overflow: auto }
  .one { padding: 9px 12px 9px 18px; min-height: 58px; content-visibility: auto; contain-intrinsic-size: auto 58px } .one + .one { border-top: 1px solid var(--line) }
  .aud { display: flex; align-items: center; gap: 6px; padding: 5px 11px; border: 1px solid var(--line); border-radius: 15px; color: var(--ink-2); max-width: 170px; flex: none } .aud:hover { border-color: var(--edge) }
  @media (max-width: 760px) { .aud { max-width: 104px; padding: 5px 9px } }
  .off :global(.k), .off .cut { opacity: .5 } .now { background: var(--tint) }
</style>
