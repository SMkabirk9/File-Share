<script>
  import { onMount } from 'svelte'
  import { Plus, ArrowDownUp, Settings, FolderOpen, Smartphone, Printer, X, House, PinOn, Share as Put, History as Past, Pulse } from './icons.js'
  import { s, t, n, api, begin, readRoute, go, dev, why, send, sorted, pinned } from './store.svelte.js'
  import Kind from './Kind.svelte'
  import Glyph from './Glyph.svelte'
  import Home from './Home.svelte'
  import Files from './Files.svelte'
  import Moves from './Moves.svelte'
  import Share from './Share.svelte'
  import Live from './Live.svelte'
  import Find from './Find.svelte'
  import History from './History.svelte'
  import Prefs from './Prefs.svelte'
  import Welcome from './Welcome.svelte'
  import Dialogs from './Dialogs.svelte'

  let error = $state('')
  let narrow = $state(false)
  onMount(() => {
    readRoute()
    window.addEventListener('hashchange', readRoute)
    const m = matchMedia('(max-width: 760px)')
    narrow = m.matches
    m.addEventListener('change', () => (narrow = m.matches))
    begin().catch((e) => (error = why(e)))
  })
  const dark = matchMedia('(prefers-color-scheme: dark)')
  let sys = $state(dark.matches)
  dark.addEventListener('change', () => (sys = dark.matches))
  $effect(() => {
    const r = document.documentElement
    r.toggleAttribute('data-dark', s.theme === 'dark' || s.theme === 'glass' || (s.theme === 'auto' && sys)); r.toggleAttribute('data-glass', s.theme === 'glass')
    document.documentElement.lang = s.lang
  })
  const owner = $derived(s.me?.owner)
  const page = $derived(s.route[0])
  const others = $derived(sorted())
  const folders = $derived(s.st?.pins.filter((x) => x.root) || [])
  const moving = $derived(s.jobs.filter((j) => ['queued', 'running', 'waiting', 'asking'].includes(j.state)).length + s.up.filter((u) => ['asking', 'running'].includes(u.state)).length)
  const taking = $derived(new Set(s.live.now.map((r) => r.from + r.who)).size)
  const clashes = $derived(s.jobs.filter((j) => j.state === 'clash').length)
  const asks = $derived(s.offers.filter((o) => o.state === 'waiting'))
  const modes = $derived({ open: t('সবার জন্য খোলা', 'Open to everyone'), limited: t('বাছাই করা অংশ খোলা', 'Chosen parts open'), password: t('পাসওয়ার্ড লাগবে', 'Password needed'), unset: t('কিছু শেয়ার করা নেই', 'Nothing shared') })
  // Files copied in Windows and pasted here ask the same as files dropped here.
  async function paste(e) {
    if (!owner || s.me.phone || page === 'd' || s.dlg || s.st?.mode === 'unset' || !(e.ctrlKey || e.metaKey) || e.key !== 'v' || /INPUT|TEXTAREA/.test(e.target.tagName)) return
    const items = await api('/local/clip').catch(() => [])
    if (items.length) s.drop = { items, text: '' }
  }
  // Files dropped on an open device go there. Anywhere else the person is asked: share them, and with whom, or send them.
  $effect(() => {
    const v = s.drop
    if (!v || !s.me || s.st?.mode === 'unset') return
    s.drop = null
    if (v.how === 'print') { s.dlg = { k: 'print', src: { local: v.items[0], name: v.text } }; return }
    if (v.items.length && v.how !== 'send' && page === 'd' && dev(s.route[1])) {
      const p = dev(s.route[1])
      send(p.id, v.items, p.write && s.route[2] ? { root: s.route[2], path: s.route[3] || '' } : {})
    } else s.dlg = { k: v.items.length && !s.me.phone && v.how !== 'send' ? 'share' : 'to', paths: v.items, text: v.text, dropped: true }
  })
</script>

<svelte:window onkeydown={paste} />
{#if error}
  <div class="mid"><h2>{t('Filezy খোলা যায়নি', 'Filezy could not open')}</h2><p class="dim">{error}</p><button class="btn main" onclick={() => location.reload()}>{t('আবার চেষ্টা করুন', 'Try again')}</button></div>
{:else if s.me && owner && s.st?.mode === 'unset'}
  <Welcome />
{:else if s.me}
  <div class="app" class:narrow>
    {#if !narrow}
      <nav class="side" aria-label={t('ডিভাইস', 'Devices')}>
        <button class="me" class:on={page === (owner ? 'share' : 'home')} onclick={() => go(owner ? 'share' : 'home')}>
          {#if owner}
            <Glyph p={{ os: s.me.os, mode: s.st.mode, locked: s.st.mode === 'password' }} w={48} />
            <span class="grow"><b class="cut">{s.st.name}</b><span class="small cut">{s.st.sharing ? modes[s.me.phone ? 'limited' : s.st.mode] : t('ফাইল শেয়ারিং বন্ধ', 'File sharing is off')}</span></span>
          {:else}
            <img src="/icon.svg" alt="" width="40" height="40" /><b class="grow">Filezy</b>
          {/if}
        </button>
        <div class="list">
          {#if owner}<button class="it" class:on={page === 'home'} onclick={() => go('home')}><House size={20} /><span class="grow">{t('সব ডিভাইস', 'All devices')}</span><span class="small num">{n(others.length)}</span></button>{/if}
          {#each folders as x (x.peer + x.root + x.path)}
            <button class="it dev" class:on={page === 'd' && s.route[1] === x.peer && s.route[2] === x.root && (s.route[3] || '') === x.path} class:away={!dev(x.peer)} title={x.at} onclick={() => go('d', x.peer, x.root, x.path)}><span class="kd"><Kind it={{ name: x.name, dir: true }} w={21} /></span><span class="grow cut">{x.name}</span><PinOn size={14} /></button>
          {/each}
          {#each others as p (p.id)}
            <button class="it dev" class:on={page === 'd' && s.route[1] === p.id} onclick={() => go('d', p.id)}>
              <Glyph {p} w={34} /><span class="grow"><span class="cut b">{p.name}</span></span>
              {#if pinned(p.id)}<PinOn size={14} aria-label={t('পিন করা', 'Pinned')} />{/if}
              {#if p.printers}<Printer size={16} aria-label={t('প্রিন্টার আছে', 'Has a printer')} />{/if}
            </button>
          {/each}
        </div>
        <div class="end">
          <button class="it" class:on={page === 'moves'} onclick={() => go('moves')}><ArrowDownUp size={20} /><span class="grow">{owner ? t('আদান-প্রদান', 'Transfers') : t('পাঠানো ফাইল', 'Sent files')}</span>{#if asks.length + clashes}<span class="pin ask">{n(asks.length + clashes)}</span>{:else if moving}<span class="pin">{n(moving)}</span>{/if}</button>
          {#if owner}<button class="it" class:on={page === 'live'} onclick={() => go('live')}><Pulse size={20} /><span class="grow">{t('লাইভ', 'Live')}</span>{#if taking}<span class="pin" aria-label={t(`${n(taking)}টি ডিভাইস এখন ফাইল নিচ্ছে`, `${taking} devices are taking files`)}>{n(taking)}</span>{/if}</button>{/if}
          {#if owner}<button class="it" class:on={page === 'history'} onclick={() => go('history')}><Past size={20} /><span class="grow">{t('ইতিহাস', 'History')}</span></button>{/if}
          {#if owner && !s.me.phone}<button class="it" onclick={() => (s.dlg = { k: 'phone' })}><Smartphone size={20} /><span class="grow">{t('ফোন যুক্ত করুন', 'Connect a phone')}</span></button>{/if}
          <button class="it" class:on={page === 'prefs'} onclick={() => go('prefs')}><Settings size={20} /><span class="grow">{t('সেটিংস', 'Settings')}</span></button>
        </div>
      </nav>
    {/if}
    <main>
      {#if s.lost}<div class="lost" role="status">{t('যোগাযোগ বিচ্ছিন্ন। আবার যুক্ত হওয়ার চেষ্টা চলছে।', 'Connection lost. Trying to reconnect.')}</div>{/if}
      <div class="view">
        {#if page === 'd'}<Files id={s.route[1]} root={s.route[2] || ''} path={s.route[3] || ''} {narrow} />
        {:else if page === 'moves'}<Moves />
        {:else if page === 'find'}<Find text={s.route[1] || ''} />
        {:else if page === 'live' && owner}<Live />
        {:else if page === 'history' && owner}<History />
        {:else if page === 'share' && owner}<Share {modes} />
        {:else if page === 'prefs'}<Prefs />
        {:else}<Home {modes} />{/if}
      </div>
    </main>
    {#if narrow && page !== 'd'}
      <nav class="tabs" aria-label={t('প্রধান মেনু', 'Main menu')}>
        <button class:on={page === 'home'} onclick={() => go('home')}><House size={22} />{t('ডিভাইস', 'Devices')}</button>
        <button class:on={['moves', 'history', 'live'].includes(page)} onclick={() => go('moves')}><span class="rel"><ArrowDownUp size={22} />{#if asks.length || clashes || moving || taking}<i class:ask={asks.length || clashes}></i>{/if}</span>{owner ? t('আদান-প্রদান', 'Transfers') : t('পাঠানো', 'Sent')}</button>
        {#if owner}<button class:on={page === 'share'} onclick={() => go('share')}><FolderOpen size={22} />{t('আমার শেয়ার', 'My shares')}</button>{/if}
        <button class:on={page === 'prefs'} onclick={() => go('prefs')}><Settings size={22} />{t('সেটিংস', 'Settings')}</button>
      </nav>
    {/if}
  </div>
{:else}
  <div class="mid"><img src="/icon.svg" alt="Filezy" width="64" height="64" /></div>
{/if}
<Dialogs />
{#if s.over && s.st?.mode !== 'unset'}<div class="over"><div><Put size={40} /><b>{page === 'd' && dev(s.route[1]) ? t(`“${dev(s.route[1]).name}”-এ পাঠাতে এখানে ছেড়ে দিন`, `Drop here to send to “${dev(s.route[1]).name}”`) : t('শেয়ার করতে বা পাঠাতে এখানে ছেড়ে দিন', 'Drop here to share or send')}</b></div></div>{/if}
<div class="toasts" aria-live="polite">
  {#each s.toasts as x (x.id)}
    <div class="toast" class:badt={x.bad} role={x.bad ? 'alert' : null}><span class="grow">{x.text}</span>
      {#if x.act}<button class="act" onclick={() => { x.run(); s.toasts = s.toasts.filter((y) => y.id !== x.id) }}>{x.act}</button>{/if}
      <button class="tx" aria-label={t('বন্ধ করুন', 'Close')} onclick={() => (s.toasts = s.toasts.filter((y) => y.id !== x.id))}><X size={16} /></button></div>
  {/each}
</div>

<style>
  .mid { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; text-align: center; padding: 24px }
  .app { height: 100%; display: flex }
  .app.narrow { flex-direction: column }
  .side { width: 268px; flex: none; display: flex; flex-direction: column; background: var(--side); border-right: 1px solid var(--side-line); color: var(--side-ink); padding: 12px }
  .me { display: flex; align-items: center; gap: 12px; padding: 10px; border-radius: 12px; margin-bottom: 10px }
  .me b { display: block; font-size: 16px; color: var(--side-strong) } .me .small { color: var(--side-dim); display: block }
  .me:hover, .it:hover { background: var(--side-hover) }
  .me.on, .it.on { background: var(--side-on); color: var(--side-strong) }
  .list { flex: 1; overflow: auto; min-height: 0; margin: 0 -4px; padding: 0 4px }
  .it { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 42px; padding: 5px 12px; border-radius: 10px }
  .it.dev { padding-left: 8px; min-height: 46px } .b { display: block }
  .kd { width: 34px; display: grid; place-items: center } .away { opacity: .55 }
  .num { color: var(--side-dim) }
  .end { border-top: 1px solid var(--side-line); padding-top: 10px; margin-top: 10px }
  .pin { min-width: 22px; padding: 0 7px; border-radius: 11px; background: var(--side-pin); color: var(--side-pin-ink); font-weight: 600; font-size: 13px; text-align: center; line-height: 22px }
  .pin.ask, i.ask { background: var(--amber); color: #1c1d20 }
  main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column }
  .view { flex: 1; min-height: 0; position: relative }
  .lost { background: var(--amber-soft); color: var(--amber-ink); padding: 8px 18px; font-weight: 600 }
  .tabs { display: flex; background: var(--tabs); border-top: 1px solid var(--line); padding: 6px 4px calc(6px + env(safe-area-inset-bottom)) }
  .tabs button { flex: 1; min-width: 0; min-height: 50px; display: flex; flex-direction: column; align-items: center; justify-content: center; font-size: 12.5px; color: var(--ink-2); gap: 1px }
  .tabs .on { color: var(--accent); font-weight: 600 }
  .rel { position: relative } .rel i { position: absolute; top: -3px; right: -6px; width: 10px; height: 10px; border-radius: 50%; background: var(--accent) }
  .over { position: fixed; inset: 0; z-index: 70; padding: 18px; background: rgba(0, 0, 0, .35); pointer-events: none } .over div { height: 100%; border: 2px dashed var(--accent); border-radius: 16px; background: var(--solid); opacity: .94; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; font-size: 18px; color: var(--accent); text-align: center }
  .toasts { position: fixed; pointer-events: none; z-index: 60; right: 20px; bottom: 20px; display: flex; flex-direction: column; gap: 8px; width: min(400px, calc(100vw - 24px)) }
  .toast { pointer-events: auto; display: flex; align-items: center; gap: 12px; padding: 11px 8px 11px 16px; border-radius: 10px; background: var(--toast); border: 1px solid rgba(255, 255, 255, .1); color: #f4f6f5; backdrop-filter: var(--blur); box-shadow: var(--shade); animation: up .18s; overflow-wrap: anywhere }
  .toast.badt { background: #6d2722 }
  .act { color: #f0cf85; font-weight: 600; padding: 6px 8px; white-space: nowrap } .tx { padding: 8px; opacity: .8 }
  @keyframes up { from { transform: translateY(12px); opacity: 0 } }
  :global(body:has(.files > .act, .barx)) .toasts { bottom: 76px }
  @media (max-width: 760px) { .toasts { right: 12px; bottom: calc(80px + env(safe-area-inset-bottom)) } }
  /* Notes must not cover the words or the buttons of a question. */
  :global(html body:has([role='dialog']):has([role='dialog'])) .toasts { top: calc(12px + env(safe-area-inset-top)); bottom: auto }
</style>
