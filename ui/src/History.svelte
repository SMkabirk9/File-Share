<script>
  import { ArrowDown, ArrowUp, FolderOpen, Trash2, X, Search, Check, More, Lock, Printer, MessageSquareText, Share } from './icons.js'
  import { s, t, n, api, tell, when, day } from './store.svelte.js'
  let log = $state.raw([]), ready = $state(false), kind = $state(''), find = $state(''), most = $state(60), open = $state(''), sel = $state.raw(new Set()), there = $state.raw(new Map())
  let wait
  const load = () => api('/local/log').then((v) => { log = v; ready = true }, () => {})
  $effect(() => { s.log; clearTimeout(wait); wait = setTimeout(load, ready ? 800 : 0); return () => clearTimeout(wait) })
  const G = { got: 'in', received: 'in', copy: 'out', view: 'out', gave: 'out', share: 'mine', unshare: 'mine', audience: 'mine', ended: 'mine', opened: 'in' }
  const I = { in: ArrowDown, out: ArrowUp, mine: Share, login: Lock, wrong_password: Lock, print: Printer, text: MessageSquareText, binned: Trash2, delete: Trash2 }
  const tabs = $derived([['', t('সব', 'All')], ['in', t('এসেছে', 'Came in')], ['out', t('গেছে', 'Went out')], ['mine', t('শেয়ার করা', 'Shared')], ['rest', t('অন্যান্য', 'Other')]])
  const say = (l) => ({
    got: t(`${l.who} থেকে কপি করেছেন`, `You copied from ${l.who}`), received: t(`${l.who} পাঠিয়েছে`, `${l.who} sent`), gave: t(`${l.who}-কে পাঠিয়েছেন`, `You sent to ${l.who}`),
    copy: t(`${l.who} কপি করেছে বা দেখেছে`, `${l.who} copied or viewed`), view: t(`${l.who} এই ডিভাইসের মাধ্যমে দেখেছে`, `${l.who} viewed through this device`), share: l.who ? t(`আপনি শেয়ার করেছেন, পাবে শুধু: ${l.who}`, `You shared with ${l.who}`) : t('আপনি সবার সঙ্গে শেয়ার করেছেন', 'You shared with everyone'), audience: l.who ? t(`এখন থেকে পাবে শুধু: ${l.who}`, `Now only for ${l.who}`) : t('এখন থেকে সবাই পাবে', 'Now for everyone'), unshare: t('আপনি শেয়ার থেকে বাদ দিয়েছেন', 'You stopped sharing'),
    login: t(`${l.who} পাসওয়ার্ড দিয়ে ঢুকেছে`, `${l.who} signed in`), wrong_password: t(`${l.who} ভুল পাসওয়ার্ড দিয়েছে`, `${l.who} entered a wrong password`), print: t(`${l.who} প্রিন্ট দিয়েছে`, `${l.who} printed`), text: t(`${l.who} লেখা পাঠিয়েছে`, `${l.who} sent a text`),
    mkdir: t(`${l.who} ফোল্ডার বানিয়েছে`, `${l.who} made a folder`), rename: t(`${l.who} নাম বদলেছে`, `${l.who} renamed`), delete: t(`${l.who} মুছেছে`, `${l.who} deleted`), binned: t('আপনি মুছেছেন', 'You deleted'), ended: t('সময় শেষ, শেয়ার বন্ধ হয়েছে', 'Time was up, no longer shared'), opened: t(`${l.who} থেকে কপি না করে খুলে দেখেছেন`, `You opened from ${l.who} without copying`) }[l.what] || l.what)
  const files = (l) => l.files || []
  const base = (p) => p.split(/[\\/]/).filter(Boolean).pop() || p
  const rows = $derived.by(() => { const f = find.trim().toLowerCase(); return log.filter((l) => (!kind || (G[l.what] || 'rest') === kind) && (!f || (l.who + ' ' + l.item + ' ' + files(l).join(' ')).toLowerCase().includes(f))) })
  const shown = $derived(rows.slice(0, most))
  const picked = $derived(rows.filter((l) => sel.has(l.id)))
  const live = $derived([...new Set(picked.flatMap(files))].filter((p) => there.get(p)))
  // Only what is on screen is looked up on the disk.
  async function look(force) {
    const v = [...new Set(shown.flatMap((l) => (l.files?.length > 1 && open !== l.id && !sel.has(l.id) ? [] : files(l))))].filter((p) => force || !there.has(p))
    if (!v.length) return
    try { const r = await api('/local/there', { paths: v }); const m = new Map(there); v.forEach((p, i) => m.set(p, r[i])); there = m } catch {}
  }
  $effect(() => { shown; open; sel; look() })
  const flip = (id) => { const v = new Set(sel); v.has(id) ? v.delete(id) : v.add(id); sel = v }
  const forget = (ids) => { sel = new Set(); tell(api('/local/log', { ids }, 'DELETE').then(load)) }
  const bin = (paths) => (s.dlg = { k: 'bin', paths, then: () => { sel = new Set(); load(); look(true) } })
</script>
{#snippet acts(p)}{#if there.get(p)}<button class="ico" title={s.st.phone ? t('খুলুন', 'Open') : t('ফোল্ডারে দেখুন', 'Show in folder')} aria-label={t(`${base(p)} দেখুন`, `Show ${base(p)}`)} onclick={() => tell(api('/local/open', { path: p }))}><FolderOpen size={19} /></button><button class="ico" title={t('ফাইলটি মুছুন', 'Delete the file')} aria-label={t(`${base(p)} ফাইলটি মুছুন`, `Delete the file ${base(p)}`)} onclick={() => bin([p])}><Trash2 size={19} /></button>{/if}{/snippet}
<div class="page"><div class="in">
  <div class="row wrap"><h1 class="grow">{t('ইতিহাস', 'History')}</h1>{#if log.length}<button class="btn" onclick={() => (s.dlg = { k: 'forget', then: () => forget([]) })}>{t('ইতিহাস খালি করুন', 'Clear history')}</button>{/if}</div>
  <div class="row wrap"><div class="tabsx" role="tablist">{#each tabs as [k, a] (k)}<button role="tab" aria-selected={kind === k} class:on={kind === k} onclick={() => { kind = k; most = 60; sel = new Set() }}>{a}</button>{/each}</div>
    <div class="find grow"><Search size={18} /><input type="search" bind:value={find} placeholder={t('ফাইল বা ডিভাইসের নাম', 'File or device name')} aria-label={t('ইতিহাসে খুঁজুন', 'Search history')} /></div></div>
  {#if rows.length}<div class="set">
    {#each shown as l, i (l.id)}
      {@const f = files(l)}{@const one = f.length === 1 ? f[0] : ''}{@const Ic = I[G[l.what]] || I[l.what] || ArrowUp}
      {#if !i || day(l.t) !== day(shown[i - 1].t)}<div class="day small dim">{day(l.t)}</div>{/if}
      <div class="ent" class:on={sel.has(l.id)}>
        <div class="row">
          <button class="ck" class:on={sel.has(l.id)} role="checkbox" aria-checked={sel.has(l.id)} aria-label={t(`${l.item || say(l)} বাছাই করুন`, `Select ${l.item || say(l)}`)} onclick={() => flip(l.id)}>{#if sel.has(l.id)}<Check size={14} />{/if}</button>
          <span class="ic"><Ic size={19} /></span>
          <div class="grow"><div class="brk">{#if l.item}<b>{l.item}</b>{:else}{say(l)}{/if}</div>
            <div class="small dim">{l.item ? say(l) + ', ' : ''}{when(l.t, true)}</div>
            {#if one}<div class="small dim brk path">{one}</div>{#if there.get(one) === false}<div class="small gone">{t('ফাইলটি আর এই জায়গায় নেই', 'The file is no longer there')}</div>{/if}{/if}
            {#if f.length > 1}<button class="small more" aria-expanded={open === l.id} onclick={() => (open = open === l.id ? '' : l.id)}>{t(`${n(f.length)}টি দেখুন`, `Show ${f.length}`)}<More size={16} /></button>{/if}</div>
          {#if one}{@render acts(one)}{/if}
          <button class="ico" title={t('ইতিহাস থেকে সরান', 'Remove from history')} aria-label={t('এই লাইনটি ইতিহাস থেকে সরান', 'Remove this line from history')} onclick={() => forget([l.id])}><X size={19} /></button>
        </div>
        {#if open === l.id}<div class="inner">{#each f as p (p)}<div class="row in1"><div class="grow"><div class="cut">{base(p)}</div><div class="small dim brk">{there.get(p) === false ? t('আর এই জায়গায় নেই', 'No longer there') : p}</div></div>{@render acts(p)}</div>{/each}</div>{/if}
      </div>
    {/each}
    {#if rows.length > most}<div><button class="btn" onclick={() => (most += 200)}>{t(`আরও ${n(rows.length - most)}টি আছে, দেখান`, `Show more (${rows.length - most})`)}</button></div>{/if}
  </div>{:else if ready}<div class="none"><h2>{log.length ? t('মিলে যায় এমন কিছু নেই', 'Nothing matches') : t('এখনো কোনো ইতিহাস নেই', 'No history yet')}</h2>{#if !log.length}<p class="dim">{t('কে কোন ফাইল কপি করল, কী এল, কী গেল, সব এখানে জমা হবে।', 'Who copied what, what came and what went is kept here.')}</p>{/if}</div>{/if}
</div></div>
{#if picked.length}<div class="barx"><button class="ico" onclick={() => (sel = new Set())} aria-label={t('বাছাই বাতিল', 'Clear selection')}><X size={20} /></button><b class="grow">{t(`${n(picked.length)}টি বাছাই`, `${picked.length} selected`)}</b>
  <button class="btn" onclick={() => forget(picked.map((l) => l.id))}>{t('ইতিহাস থেকে সরান', 'Remove from history')}</button>{#if live.length}<button class="btn danger" onclick={() => bin(live)}><Trash2 size={18} />{t(`${n(live.length)}টি ফাইল মুছুন`, `Delete ${live.length} files`)}</button>{/if}</div>{/if}
<style>
  .tabsx { display: flex; gap: 2px; padding: 3px; border-radius: 10px; background: var(--sink); border: 1px solid var(--line); overflow-x: auto; max-width: 100% } .tabsx button { padding: 6px 13px; border-radius: 7px; white-space: nowrap; color: var(--ink-2) } .tabsx .on { background: var(--tint); color: var(--ink); font-weight: 600 }
  .find { min-width: 200px } .set > .day { padding: 10px 18px 6px; background: var(--sink) } .set > .ent { padding: 11px 10px 11px 18px } .ent.on { background: var(--tint) } .brk { overflow-wrap: anywhere } .path { opacity: .85 } .gone { color: var(--ink-3) }
  .ic { width: 34px; height: 34px; border-radius: 9px; background: var(--sink); display: grid; place-items: center; color: var(--accent); flex: none } .ent .ico { width: 36px }
  .more { display: inline-flex; align-items: center; gap: 4px; color: var(--accent); padding: 3px 0 } .inner { margin: 8px 0 2px 78px; max-height: 320px; overflow: auto } .in1 { min-height: 46px; border-top: 1px solid var(--line); content-visibility: auto; contain-intrinsic-size: auto 46px }
  .none { padding: 34px 28px; border: 1px dashed var(--ink-3); border-radius: 14px; background: var(--panel); display: flex; flex-direction: column; gap: 8px }
  .barx { position: absolute; left: 0; right: 0; bottom: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 20px; background: var(--solid); backdrop-filter: var(--blur); border-top: 1px solid var(--line) }
  @media (max-width: 760px) { .inner { margin-left: 0 } .ent .row { gap: 9px } .set > .ent { padding: 11px 4px 11px 12px } .barx { padding: 8px 10px } .ic { display: none } }
</style>
