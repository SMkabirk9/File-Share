<script>
  import { Printer, Plus, Radar, Smartphone, Lock, Send } from 'lucide-svelte'
  import { s, t, n, go, api, fail, toast } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  let { modes } = $props()
  let busy = $state(false), net = $state(null)
  const owner = $derived(s.me.owner)
  const look = () => api('/local/check').then((v) => (net = v)).catch(() => {})
  if (s.me.owner && s.me.os === 'windows') look()
  async function open() { fixing = true; try { await api('/local/open', { path: 'private' }) } catch (e) { fail(e) } await look(); fixing = false; if (net?.profile !== 'public') { toast(t('নেটওয়ার্ক ঠিক হয়েছে', 'The network is set')); scan() } }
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
      <button class="btn" onclick={scan} disabled={busy}><Radar size={18} />{busy ? t('খোঁজা হচ্ছে…', 'Searching…') : t('আবার খুঁজুন', 'Search again')}</button>
      <button class="btn" onclick={() => (s.dlg = { k: 'printfile' })}><Printer size={18} />{t('ফাইল প্রিন্ট করুন', 'Print a file')}</button>
    {/if}
  </header>
  {#if !owner}<p class="dim">{t(`“${s.me.name}” পিসির মাধ্যমে আপনি এই নেটওয়ার্কের ডিভাইসগুলো দেখছেন। একটি বেছে নিন।`, `You see the devices of this network through “${s.me.name}”. Choose one.`)}</p>{/if}
  {#if net?.profile === 'public'}
    <div class="fix row wrap"><div class="grow"><b>{t('উইন্ডোজ এখন অন্য ডিভাইসকে ঢুকতে দিচ্ছে না', 'Windows is keeping other devices out')}</b><div>{t('এই নেটওয়ার্ক “Public” করা আছে। বাসা বা অফিসের নিজের নেটওয়ার্ক হলে এটি “Private” করে দিন। উইন্ডোজ একবার অনুমতি চাইবে।', 'This network is set to “Public”. If it is your own home or office network, make it “Private”. Windows asks for permission once.')}</div></div>
      <button class="btn main" disabled={fixing} onclick={open}>{t('Private করুন', 'Make it private')}</button></div>
  {/if}
  {#if s.peers.length}
    <div class="grid">
      {#each s.peers as p (p.id)}
        <div class="card">
          <button class="open" onclick={() => go('d', p.id)}>
            <Glyph {p} w={72} />
            <span class="grow"><span class="nm">{p.name}</span>
              <span class="small dim st">{#if p.locked}<Lock size={14} />{/if}{p.os === 'android' ? t('ফোন', 'Phone') : p.mode === 'password' && !p.locked ? t('পাসওয়ার্ড দেওয়া আছে', 'Signed in') : modes[p.mode]}</span></span>
          </button>
          <div class="acts">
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
  .in { max-width: 1080px !important }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 14px }
  .card { background: var(--panel); border: 1px solid var(--line); border-radius: 14px; display: flex; align-items: center; padding-right: 8px; --glyph: #23423a }
  .card:hover { border-color: var(--pine) }
  .open { flex: 1; min-width: 0; display: flex; align-items: center; gap: 14px; padding: 14px 6px 14px 16px }
  .nm { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; font-size: 17px; font-weight: 600; line-height: 1.35; overflow-wrap: anywhere }
  .st { display: flex; align-items: center; gap: 5px }
  .acts { display: flex; flex-direction: column }
  .none { display: flex; flex-direction: column; gap: 12px; padding: 34px 28px; background: var(--panel); border: 1px dashed var(--ink-3); border-radius: 14px }
  .warn { background: var(--turmeric-soft); color: var(--turmeric-ink); font-weight: 600; border-radius: 11px 11px 0 0 }
  .fix { background: var(--turmeric-soft); border: 1.5px solid var(--turmeric); border-radius: 14px; padding: 16px 18px }
  .fix .grow { flex-basis: 320px }
  @media (max-width: 760px) { header h1 { flex-basis: 100% } .grid { grid-template-columns: 1fr } }
</style>
