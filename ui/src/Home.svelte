<script>
  import { Printer, Plus, Radar, Smartphone, Lock, Send, Pin, PinOn, X, Search, Tell } from './icons.js'
  import { s, t, n, go, api, fail, toast, pin, pinned, sorted, dev } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  import Kind from './Kind.svelte'
  let { modes } = $props()
  let busy = $state(false), net = $state(null)
  const owner = $derived(s.me.owner)
  const look = () => api('/local/check').then((v) => (net = v)).catch(() => {})
  if (s.me.owner && s.me.os === 'windows') look()
  async function open() { fixing = true; try { await api('/local/open', { path: 'private' }) } catch (e) { fail(e) } await look(); fixing = false; if (net?.profile !== 'public') { toast(t('নেটওয়ার্ক ঠিক হয়েছে', 'The network is set')); scan() } }
  let word = $state(''), hide = $state(localStorage.newer || '')
  const fresh = $derived(owner && s.st.newer && s.st.newer.version !== hide ? s.st.newer : null)
  let fixing = $state(false), asked = $state(false)
  async function scan() {
    busy = asked = true
    try {
      net = await api('/local/check')
      const r = await api('/local/scan', {})
      toast(r.found ? t(`${n(r.found)}টি ডিভাইস পাওয়া গেছে`, `${r.found} devices found`) : t('নতুন কোনো ডিভাইস পাওয়া যায়নি', 'No new device found'))
    } catch (e) { fail(e) }
    busy = false
  }
</script>
<div class="page"><div class="in">
  <header class="row wrap">
    <h1 class="grow">{owner ? t('আপনার নেটওয়ার্কের ডিভাইস', 'Devices on your network') : s.me.name}</h1>
    {#if owner}
      <button class="btn" disabled={!s.peers.length} onclick={() => (s.dlg = { k: 'to', paths: [] })}><Send size={18} />{t('পাঠান', 'Send')}</button>
      <button class="btn" onclick={scan} disabled={busy}><Radar size={18} />{busy ? t('খোঁজা হচ্ছে…', 'Searching…') : t('আবার খুঁজুন', 'Search again')}</button>
      <button class="btn" onclick={() => (s.dlg = { k: 'printfile' })}><Printer size={18} />{t('ফাইল প্রিন্ট করুন', 'Print a file')}</button>
    {/if}
  </header>
  {#if !owner}<p class="dim">{t(`“${s.me.name}” পিসির মাধ্যমে আপনি এই নেটওয়ার্কের ডিভাইসগুলো দেখছেন। একটি বেছে নিন।`, `You see the devices of this network through “${s.me.name}”. Choose one.`)}</p>{/if}
  {#if fresh}<div class="set"><div class="row wrap"><Tell size={22} /><div class="grow"><b>{t(`Filezy ${fresh.version} এসেছে`, `Filezy ${fresh.version} is out`)}</b><div class="small dim">{t('নামিয়ে ইনস্টল করলে আপনার সব সেটিংস আর শেয়ার আগের মতোই থাকবে।', 'Install it over this one; your settings and shares stay.')}</div></div><button class="btn" onclick={() => (localStorage.newer = hide = fresh.version)}>{t('পরে', 'Later')}</button><a class="btn main" href={fresh.url} target="_blank" rel="noopener noreferrer">{t('দেখুন', 'View')}</a></div></div>{/if}
  {#if s.peers.length}<form class="find" onsubmit={(e) => { e.preventDefault(); if (word.trim()) go('find', word.trim()) }}><Search size={18} /><input type="search" bind:value={word} placeholder={t('সব ডিভাইসে একসাথে ফাইল খুঁজুন', 'Search files on all devices')} aria-label={t('সব ডিভাইসে একসাথে ফাইল খুঁজুন', 'Search files on all devices')} />{#if word.trim()}<button class="go">{t('খুঁজুন', 'Search')}</button>{/if}</form>{/if}
  {#if net?.profile === 'public'}
    <div class="fix row wrap"><div class="grow"><b>{t('উইন্ডোজ এখন অন্য ডিভাইসকে ঢুকতে দিচ্ছে না', 'Windows is keeping other devices out')}</b><div>{t('এই নেটওয়ার্ক “Public” করা আছে। বাসা বা অফিসের নিজের নেটওয়ার্ক হলে এটি “Private” করে দিন। উইন্ডোজ একবার অনুমতি চাইবে।', 'This network is set to “Public”. If it is your own home or office network, make it “Private”. Windows asks for permission once.')}</div></div>
      <button class="btn main" disabled={fixing} onclick={open}>{t('Private করুন', 'Make it private')}</button></div>
  {/if}
  {#if owner && s.st.pins.some((x) => x.root)}
    <section class="pins" aria-label={t('পিন করা ফোল্ডার', 'Pinned folders')}>{#each s.st.pins.filter((x) => x.root) as x (x.peer + x.root + x.path)}
      <div class="pn" class:away={!dev(x.peer)}><button class="open" onclick={() => go('d', x.peer, x.root, x.path)}><Kind it={{ name: x.name, dir: true }} /><span class="grow"><b class="cut">{x.name}</b><span class="small dim cut">{dev(x.peer)?.name || t(`${x.at}, এখন বন্ধ`, `${x.at}, off now`)}</span></span></button>
        <button class="ico" title={t('পিন খুলুন', 'Unpin')} aria-label={t(`${x.name} পিন খুলুন`, `Unpin ${x.name}`)} onclick={() => pin(x.peer, x.root, x.path)}><X size={17} /></button></div>{/each}</section>
  {/if}
  {#if s.peers.length}
    <div class="grid">
      {#each sorted() as p (p.id)}
        <div class="card">
          <button class="open" onclick={() => go('d', p.id)}>
            <Glyph {p} w={72} />
            <span class="grow"><span class="nm">{p.name}</span>
              <span class="small dim st">{#if p.locked}<Lock size={14} />{/if}{p.os === 'android' ? t('ফোন', 'Phone') : p.mode === 'password' && !p.locked ? t('পাসওয়ার্ড দেওয়া আছে', 'Signed in') : modes[p.mode]}</span></span>
          </button>
          <div class="acts">
            {#if owner}<button class="ico" title={pinned(p.id) ? t('পিন খুলুন', 'Unpin') : t('পিন করুন', 'Pin')} aria-label={pinned(p.id) ? t(`${p.name} পিন খুলুন`, `Unpin ${p.name}`) : t(`${p.name} পিন করুন`, `Pin ${p.name}`)} aria-pressed={!!pinned(p.id)} onclick={() => pin(p.id)}>{#if pinned(p.id)}<PinOn size={19} />{:else}<Pin size={19} />{/if}</button>{/if}
            <button class="ico" title={t('ফাইল বা লেখা পাঠান', 'Send files or text')} aria-label={t(`${p.name}-এ পাঠান`, `Send to ${p.name}`)} disabled={p.receive === 'off'} onclick={() => (s.dlg = { k: 'send', id: p.id })}><Send size={19} /></button>
            {#if p.printers}<button class="ico" title={t('এর প্রিন্টারে প্রিন্ট করুন', 'Print on its printer')} aria-label={t(`${p.name}-এর প্রিন্টারে প্রিন্ট করুন`, `Print on the printer of ${p.name}`)} onclick={() => (s.dlg = { k: 'printfile', to: p.id })}><Printer size={19} /></button>{/if}
          </div>
        </div>
      {/each}
    </div>
  {:else}
    <div class="none">
      <h2>{t('এখনো অন্য কোনো ডিভাইস দেখা যাচ্ছে না', 'No other device is visible yet')}</h2>
      <p class="dim">{t('অন্য পিসিতে Filezy ইনস্টল করে চালু করলে কয়েক সেকেন্ডের মধ্যে সেটি এখানে চলে আসবে।', 'Install and start Filezy on another PC and it appears here within seconds.')}</p>
      <div class="row wrap"><button class="btn main" onclick={() => (s.dlg = { k: 'phone' })}><Smartphone size={18} />{t('ফোন যুক্ত করুন', 'Connect a phone')}</button>
        <button class="btn" onclick={() => (s.dlg = { k: 'add' })}><Plus size={18} />{t('ঠিকানা দিয়ে যোগ করুন', 'Add by address')}</button></div>
    </div>
  {/if}
  {#if owner && (!s.peers.length || asked)}
    <section class="sect">
      <h2>{t('অন্য পিসি দেখা না গেলে', 'If another PC does not appear')}</h2>
      <div class="set">
        {#if net && !net.ips.length}<div class="warn">{t('এই ডিভাইসটি কোনো নেটওয়ার্কে যুক্ত নেই। Wi-Fi বা কেবল দেখুন।', 'This device is not on any network. Check the Wi-Fi or the cable.')}</div>{/if}
        <div>{t('দুটি পিসিই একই রাউটার বা Wi-Fi-তে যুক্ত থাকতে হবে। রাউটারের “Guest” Wi-Fi-তে ডিভাইসগুলো একে অন্যকে দেখতে পায় না।', 'Both PCs must be on the same router or Wi-Fi. On a router’s “Guest” Wi-Fi devices cannot see each other.')}</div>
        <div>{t('অন্য পিসিতেও উইন্ডোজের নেটওয়ার্ক “Private” করা আছে কি না দেখুন।', 'Check that the other PC’s network is also set to “Private” in Windows.')}</div>
        <div class="row wrap"><div class="grow">{t('তবুও না এলে অন্য পিসির ঠিকানা লিখে যোগ করুন। এই ডিভাইসের ঠিকানা: ', 'Still missing? Add it by its address. The address of this device: ')}<b>{s.st.ips[0] || '–'}</b></div>
          <button class="btn" onclick={() => (s.dlg = { k: 'add' })}>{t('ঠিকানা দিয়ে যোগ করুন', 'Add by address')}</button></div>
      </div>
    </section>
  {/if}
</div></div>
<style>
  .go { color: var(--accent); font-weight: 600; padding: 6px 12px }
  .in { max-width: 1080px !important }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 14px }
  .card { background: var(--panel); box-shadow: var(--hi); border: 1px solid var(--line); border-radius: 12px; display: flex; align-items: center; padding-right: 8px; }
  .card:hover { border-color: var(--edge) }
  .open { flex: 1; min-width: 0; display: flex; align-items: center; gap: 14px; padding: 14px 6px 14px 16px }
  .nm { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: 16px; font-weight: 600; line-height: 1.4; overflow-wrap: anywhere }
  .st { display: flex; align-items: center; gap: 5px }
  .acts { display: flex; flex-wrap: wrap; justify-content: flex-end; max-width: 84px }
  .pins { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 10px } .pn { display: flex; align-items: center; background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding-right: 4px } .pn:hover { border-color: var(--edge) } .pn .open { padding: 9px 4px 9px 14px; gap: 11px } .pn b, .pn .small { display: block } .away { opacity: .6 }
  .none { display: flex; flex-direction: column; gap: 12px; padding: 34px 28px; background: var(--panel); border: 1px dashed var(--ink-3); border-radius: 14px }
  .warn { background: var(--amber-soft); color: var(--amber-ink); font-weight: 600; border-radius: 11px 11px 0 0 }
  .fix { background: var(--amber-soft); border: 1.5px solid var(--amber); border-radius: 14px; padding: 16px 18px }
  .fix .grow { flex-basis: 320px }
  @media (max-width: 760px) { header h1 { flex-basis: 100% } .grid { grid-template-columns: 1fr } }
</style>
