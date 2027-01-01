<script>
  import { onMount } from 'svelte'
  import { Plus, ArrowDownUp, Settings, FolderOpen, Smartphone, Printer, X, House } from 'lucide-svelte'
  import { s, t, n, begin, readRoute, go, dev, why, send } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  import Home from './Home.svelte'
  import Files from './Files.svelte'
  import Moves from './Moves.svelte'
  import Share from './Share.svelte'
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
    document.documentElement.toggleAttribute('data-dark', s.theme === 'dark' || (s.theme === 'auto' && sys))
    document.documentElement.lang = s.lang
  })
  const owner = $derived(s.me?.owner)
  const page = $derived(s.route[0])
  const others = $derived(s.peers)
  const moving = $derived(s.jobs.filter((j) => ['queued', 'running', 'waiting', 'asking'].includes(j.state)).length + s.up.filter((u) => ['asking', 'running'].includes(u.state)).length)
  const asks = $derived(s.offers.filter((o) => o.state === 'waiting'))
  const modes = $derived({ open: t('সবার জন্য খোলা', 'Open to everyone'), limited: t('বাছাই করা অংশ খোলা', 'Chosen parts open'), password: t('পাসওয়ার্ড লাগবে', 'Password needed'), unset: t('এখনো কিছু খোলা নেই', 'Nothing open yet') })
  // Files dropped on the window go to the device on screen, or ask which one.
  $effect(() => {
    const v = s.drop
    if (!v || !s.me || s.st?.mode === 'unset') return
    s.drop = null
    if (v.items.length && page === 'd' && dev(s.route[1])) {
      const p = dev(s.route[1])
      send(p.id, v.items, p.write && s.route[2] ? { root: s.route[2], path: s.route[3] || '' } : {})
    } else s.dlg = { k: 'to', paths: v.items, text: v.text }
  })
</script>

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
            <span class="grow"><b class="cut">{s.st.name}</b><span class="small cut">{modes[s.me.phone ? 'limited' : s.st.mode]}</span></span>
          {:else}
            <img src="/icon.svg" alt="" width="40" height="40" /><b class="grow">Filezy</b>
          {/if}
        </button>
        <div class="list">
          {#if owner}<button class="it" class:on={page === 'home'} onclick={() => go('home')}><House size={20} strokeWidth={1.8} /><span class="grow">{t('সব ডিভাইস', 'All devices')}</span><span class="small num">{n(others.length)}</span></button>{/if}
          {#each others as p (p.id)}
            <button class="it dev" class:on={page === 'd' && s.route[1] === p.id} onclick={() => go('d', p.id)}>
              <Glyph {p} w={34} /><span class="grow"><span class="cut b">{p.name}</span></span>
              {#if p.printers}<Printer size={16} strokeWidth={1.8} aria-label={t('প্রিন্টার আছে', 'Has a printer')} />{/if}
            </button>
          {/each}
        </div>
        <div class="end">
          <button class="it" class:on={page === 'moves'} onclick={() => go('moves')}><ArrowDownUp size={20} strokeWidth={1.8} /><span class="grow">{owner ? t('আদান-প্রদান', 'Transfers') : t('পাঠানো ফাইল', 'Sent files')}</span>{#if asks.length}<span class="pin ask">{n(asks.length)}</span>{:else if moving}<span class="pin">{n(moving)}</span>{/if}</button>
          {#if owner && !s.me.phone}<button class="it" onclick={() => (s.dlg = { k: 'phone' })}><Smartphone size={20} strokeWidth={1.8} /><span class="grow">{t('ফোন যুক্ত করুন', 'Connect a phone')}</span></button>{/if}
          <button class="it" class:on={page === 'prefs'} onclick={() => go('prefs')}><Settings size={20} strokeWidth={1.8} /><span class="grow">{t('সেটিংস', 'Settings')}</span></button>
        </div>
      </nav>
    {/if}
    <main>
      {#if s.lost}<div class="lost" role="status">{t('যোগাযোগ বিচ্ছিন্ন। আবার যুক্ত হওয়ার চেষ্টা চলছে।', 'Connection lost. Trying to reconnect.')}</div>{/if}
      <div class="view">
        {#if page === 'd'}<Files id={s.route[1]} root={s.route[2] || ''} path={s.route[3] || ''} {narrow} />
        {:else if page === 'moves'}<Moves />
        {:else if page === 'share' && owner}<Share {modes} />
        {:else if page === 'prefs'}<Prefs />
        {:else}<Home {modes} />{/if}
      </div>
    </main>
    {#if narrow && page !== 'd'}
      <nav class="tabs" aria-label={t('প্রধান মেনু', 'Main menu')}>
        <button class:on={page === 'home'} onclick={() => go('home')}><House size={22} />{t('ডিভাইস', 'Devices')}</button>
        <button class:on={page === 'moves'} onclick={() => go('moves')}><span class="rel"><ArrowDownUp size={22} />{#if asks.length || moving}<i class:ask={asks.length}></i>{/if}</span>{owner ? t('আদান-প্রদান', 'Transfers') : t('পাঠানো', 'Sent')}</button>
        {#if owner}<button class:on={page === 'share'} onclick={() => go('share')}><FolderOpen size={22} />{t('আমার শেয়ার', 'My shares')}</button>{/if}
        <button class:on={page === 'prefs'} onclick={() => go('prefs')}><Settings size={22} />{t('সেটিংস', 'Settings')}</button>
      </nav>
    {/if}
  </div>
{:else}
  <div class="mid"><img src="/icon.svg" alt="Filezy" width="64" height="64" /></div>
{/if}
<Dialogs />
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
  .side { width: 268px; flex: none; display: flex; flex-direction: column; background: var(--side, #0d3a31); color: #dcebe6; --glyph: #06241d; padding: 12px }
  .me { display: flex; align-items: center; gap: 12px; padding: 10px; border-radius: 12px; margin-bottom: 10px }
  .me b { display: block; font-size: 17px; color: #fff } .me .small { color: #a9cbc1; display: block }
  .me:hover, .it:hover { background: rgba(255, 255, 255, .07) }
  .me.on, .it.on { background: rgba(255, 255, 255, .14); color: #fff }
  .side :focus-visible { outline-color: #8fd8c2 }
  .list { flex: 1; overflow: auto; min-height: 0; margin: 0 -4px; padding: 0 4px }
  .it { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 42px; padding: 5px 12px; border-radius: 10px }
  .it.dev { padding-left: 8px; min-height: 46px } .b { display: block }
  .num { color: #a9cbc1 }
  .end { border-top: 1px solid rgba(255, 255, 255, .14); padding-top: 10px; margin-top: 10px }
  .pin { min-width: 22px; padding: 0 7px; border-radius: 11px; background: #8fd8c2; color: #06241d; font-weight: 600; font-size: 13px; text-align: center; line-height: 22px }
  .pin.ask, i.ask { background: var(--turmeric) }
  main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column }
  .view { flex: 1; min-height: 0 }
  .lost { background: var(--turmeric-soft); color: var(--turmeric-ink); padding: 8px 18px; font-weight: 600 }
  .tabs { display: flex; background: var(--panel); border-top: 1px solid var(--line); padding: 6px 4px calc(6px + env(safe-area-inset-bottom)) }
  .tabs button { flex: 1; min-width: 0; min-height: 50px; display: flex; flex-direction: column; align-items: center; justify-content: center; font-size: 12.5px; color: var(--ink-2); gap: 1px }
  .tabs .on { color: var(--pine); font-weight: 600 }
  .rel { position: relative } .rel i { position: absolute; top: -3px; right: -6px; width: 10px; height: 10px; border-radius: 50%; background: var(--pine) }
  .toasts { position: fixed; z-index: 60; right: 20px; bottom: 20px; display: flex; flex-direction: column; gap: 8px; width: min(400px, calc(100vw - 24px)) }
  .toast { display: flex; align-items: center; gap: 12px; padding: 11px 8px 11px 16px; border-radius: 12px; background: #14312a; color: #fff; box-shadow: var(--shade); animation: up .18s; overflow-wrap: anywhere }
  .toast.badt { background: #7d1a14 }
  .act { color: #ffd277; font-weight: 600; padding: 6px 8px; white-space: nowrap } .tx { padding: 8px; opacity: .8 }
  @keyframes up { from { transform: translateY(12px); opacity: 0 } }
  @media (max-width: 760px) { .toasts { right: 12px; bottom: calc(80px + env(safe-area-inset-bottom)) }
    /* A question opens from the bottom of a phone's screen; notes must not cover its words. */
    :global(body:has([role='dialog'])) .toasts { top: calc(12px + env(safe-area-inset-top)); bottom: auto } }
</style>
