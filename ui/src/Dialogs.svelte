<script>
  import { onMount } from 'svelte'
  import { FileUp, FolderUp, MessageSquareText, Copy } from 'lucide-svelte'
  import { s, t, n, size, api, at, q, dev, why, fail, toast, set, pick, send, upload, tell, canPrint } from './store.svelte.js'
  import Modal from './Modal.svelte'
  import Glyph from './Glyph.svelte'
  import Print from './Print.svelte'
  const d = $derived(s.dlg)
  let v = $state(''), err = $state(''), busy = $state(false), text = $state(false), seen
  $effect(() => { if (d !== seen) { seen = d; err = ''; busy = false; text = false; v = d?.k === 'rename' ? d.it.name : '' } })
  const close = () => (s.dlg = null)
  async function run(f, done) { busy = true; err = ''; try { await f(); const th = s.dlg?.then; close(); if (done) toast(done); th?.() } catch (e) { err = why(e); busy = false } }
  async function files(kind) { const id = d.id, x = await pick(kind); if (x.length) { close(); send(id, x.map((y) => y.path)) } }
  function chosen(e) { const f = [...e.target.files]; if (f.length) { const id = d.id; close(); upload(id, f) } }
  const ask = $derived(s.me?.owner && s.route[0] !== 'moves' ? s.offers.find((o) => o.state === 'waiting') : null)
  let later = $state('')
  const enter = (f) => (e) => { if (e.key === 'Enter' && !busy) f() }
  const rename = () => run(() => api(at(d.id, 'rename'), { root: d.it.root, path: d.it.path, name: v }))
  const mkdir = () => run(() => api(at(d.id, 'mkdir'), { root: d.root, path: d.path, name: v }))
  const add = () => run(() => api('/local/add', { addr: v }), t('ডিভাইসটি যোগ হয়েছে', 'Device added'))
  const newpw = () => run(() => api('/local/settings', d.mode ? { mode: 'password', password: v } : { password: v }), t('পাসওয়ার্ড সেট হয়েছে', 'Password set'))
  const say = () => run(async () => { if (s.me.owner) await api('/local/text', { peer: d.id, text: v }); else await api(at(d.id, 'offer'), { text: v }) }, t('লেখা পাঠানো হয়েছে', 'Text sent'))
</script>
{#snippet no()}<button class="btn" onclick={close}>{t('বাতিল', 'Cancel')}</button>{/snippet}
{#snippet oops()}{#if err}<p class="bad" role="alert">{err}</p>{/if}{/snippet}
{#if d?.k === 'send'}
  <Modal title={t(`${dev(d.id)?.name || ''}-এ পাঠান`, `Send to ${dev(d.id)?.name || ''}`)}>
    {#if text}
      <textarea class="field" bind:value={v} aria-label={t('লেখা', 'Text')} placeholder={t('লেখা বা লিংক', 'Text or link')}></textarea>{@render oops()}
    {:else}<div class="col">
      {#if s.me.owner}<button class="btn big" onclick={() => files('send')}><FileUp size={20} />{t('ফাইল বেছে নিন', 'Choose files')}</button>
        <button class="btn big" onclick={() => files('sendfolder')}><FolderUp size={20} />{t('পুরো ফোল্ডার বেছে নিন', 'Choose a whole folder')}</button>
      {:else}<label class="btn big"><FileUp size={20} />{t('ছবি, ভিডিও বা ফাইল বেছে নিন', 'Choose photos, videos or files')}<input type="file" multiple hidden onchange={chosen} /></label>{/if}
      <button class="btn big" onclick={() => { text = true; v = '' }}><MessageSquareText size={20} />{t('লেখা বা লিংক পাঠান', 'Send text or a link')}</button>
      {#if s.me.owner && !s.me.phone}<p class="small dim">{t('ফাইল টেনে এনে এই জানালায় ছেড়ে দিলেও পাঠানো যায়।', 'You can also drop files on this window.')}</p>{/if}
    </div>{/if}
    {#snippet foot()}{@render no()}{#if text}<button class="btn main" disabled={!v.trim() || busy} onclick={say}>{t('পাঠান', 'Send')}</button>{/if}{/snippet}
  </Modal>
{:else if d?.k === 'to'}
  <Modal title={t('কোন ডিভাইসে পাঠাবেন?', 'Send to which device?')}>
    <div class="col">{#each s.peers.filter((p) => p.receive !== 'off') as p (p.id)}<button class="btn big l" onclick={() => { const x = d; close(); if (x.paths.length) send(p.id, x.paths); else api('/local/text', { peer: p.id, text: x.text }).then(() => toast(t('লেখা পাঠানো হয়েছে', 'Text sent')), fail) }}><Glyph {p} w={34} /><span class="cut">{p.name}</span></button>{:else}<p class="dim">{t('এখন কোনো ডিভাইস পাওয়া যাচ্ছে না।', 'No device can be reached now.')}</p>{/each}</div>
    {#snippet foot()}{@render no()}{/snippet}
  </Modal>
{:else if d?.k === 'phone'}
  <Modal title={t('ফোন যুক্ত করুন', 'Connect a phone')}>
    {#if s.st.url && s.st.allow_browser}
      <img class="qr" src="/local/qr?{s.st.url}" alt={s.st.url} />
      <p>{t('ফোনটি একই Wi-Fi-তে রেখে ক্যামেরা দিয়ে এই কোড স্ক্যান করুন। অথবা ফোনের ব্রাউজারে লিখুন:', 'Keep the phone on the same Wi-Fi and scan this code with its camera. Or type this in its browser:')}</p>
      <div class="row adr"><b class="grow">{s.st.url}</b><button class="ico" aria-label={t('ঠিকানা কপি করুন', 'Copy address')} onclick={() => navigator.clipboard.writeText(s.st.url).then(() => toast(t('ঠিকানা কপি হয়েছে', 'Address copied')))}><Copy size={18} /></button></div>
      <p class="small dim">{t('ব্রাউজারে কোনো অ্যাপ লাগে না, iPhone-এও চলে। ফোনের ফাইল অন্যদের দেখাতে চাইলে Android অ্যাপটি ইনস্টল করুন।', 'The browser needs no app and works on iPhone too. To share files from a phone, install the Android app.')}</p>
    {:else if !s.st.allow_browser}<p>{t('সেটিংসে “ফোন ও ব্রাউজার দিয়ে ঢোকা” বন্ধ করা আছে।', '“Access from phone browsers” is off in the settings.')}</p><button class="btn main" onclick={() => set({ allow_browser: true })}>{t('চালু করুন', 'Turn on')}</button>
    {:else}<p>{t('এই পিসি কোনো নেটওয়ার্কে যুক্ত নেই। Wi-Fi বা কেবল লাগিয়ে আবার দেখুন।', 'This PC is not on a network. Connect Wi-Fi or a cable and look again.')}</p>{/if}
    {#snippet foot()}<button class="btn" onclick={close}>{t('বন্ধ করুন', 'Close')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'add'}
  <Modal title={t('ঠিকানা দিয়ে যোগ করুন', 'Add by address')}>
    <label class="q"><span>{t('অন্য ডিভাইসের ঠিকানা', 'Address of the other device')}</span><input class="field" bind:value={v} placeholder="192.168.0.5" inputmode="decimal" onkeydown={enter(add)} /></label>
    <p class="small dim">{t('অন্য ডিভাইসে “সব ডিভাইস” পাতার নিচে বা “ফোন যুক্ত করুন” চাপলে এর ঠিকানা দেখা যায়।', 'On the other device it is shown under “Connect a phone”.')}</p>{@render oops()}
    {#snippet foot()}{@render no()}<button class="btn main" disabled={!v.trim() || busy} onclick={add}>{busy ? t('খোঁজা হচ্ছে…', 'Searching…') : t('যোগ করুন', 'Add')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'newpw'}
  <Modal title={t('পাসওয়ার্ড দিন', 'Set a password')}>
    <label class="q"><span>{t('নতুন পাসওয়ার্ড', 'New password')}</span><input class="field" bind:value={v} autocomplete="off" onkeydown={enter(newpw)} /></label>
    <p class="small dim">{t('যাকে এটি দেবেন, সে এই পিসির সব ফাইল দেখতে ও কপি করতে পারবে। ৫ বার ভুল দিলে কিছুক্ষণ বন্ধ থাকে।', 'Whoever has it can view and copy all files of this PC. Five wrong tries lock it for a while.')}</p>{@render oops()}
    {#snippet foot()}{@render no()}<button class="btn main" disabled={v.length < 4 || busy} onclick={newpw}>{t('সেট করুন', 'Set')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'openall'}
  <Modal title={t('সবার জন্য খুলে দেবেন?', 'Open to everyone?')}>
    <p>{t('নেটওয়ার্কে থাকা যে কেউ এই পিসির সব ড্রাইভ ও ব্যক্তিগত ফোল্ডার দেখতে ও কপি করতে পারবে। কোনো পাসওয়ার্ড লাগবে না।', 'Anyone on the network can view and copy all drives and personal folders of this PC, with no password.')}</p>
    {#snippet foot()}{@render no()}<button class="btn main" onclick={() => { close(); set({ mode: 'open' }) }}>{t('খুলে দিন', 'Open it')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'mkdir' || d?.k === 'rename'}
  {@const f = d.k === 'mkdir' ? mkdir : rename}
  <Modal title={d.k === 'mkdir' ? t('নতুন ফোল্ডার', 'New folder') : t('নাম বদলান', 'Rename')}>
    <input class="field" bind:value={v} aria-label={t('নাম', 'Name')} onkeydown={enter(f)} />{@render oops()}
    {#snippet foot()}{@render no()}<button class="btn main" disabled={!v.trim() || busy} onclick={f}>{d.k === 'mkdir' ? t('তৈরি করুন', 'Create') : t('নাম বদলান', 'Rename')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'delete'}
  <Modal title={d.items.length === 1 ? t(`“${d.items[0].name}” মুছবেন?`, `Delete “${d.items[0].name}”?`) : t(`${n(d.items.length)}টি জিনিস মুছবেন?`, `Delete ${d.items.length} items?`)}>
    <p>{t(`এটি ${dev(d.id)?.name || ''} পিসি থেকে মুছে রিসাইকেল বিনে যাবে। দরকার হলে ওই পিসি থেকে ফিরিয়ে আনা যাবে।`, `It is deleted from ${dev(d.id)?.name || ''} and goes to its recycle bin, where it can be restored.`)}</p>{@render oops()}
    {#snippet foot()}{@render no()}<button class="btn danger main" disabled={busy} onclick={() => run(async () => { for (const i of d.items) await api(at(d.id, 'delete'), { root: i.root, path: i.path }) }, t('মুছে ফেলা হয়েছে', 'Deleted'))}>{t('মুছুন', 'Delete')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'print' || d?.k === 'printfile'}
  {#key d}<Print {d} />{/key}
{:else if ask && ask.id !== later}
  <Modal title={t(`${ask.name} ফাইল পাঠাতে চায়`, `${ask.name} wants to send files`)} close={() => (later = ask.id)}>
    <p>{t(`${n(ask.count)}টি ফাইল, মোট ${size(ask.total)}`, `${ask.count} files, ${size(ask.total)} in total`)}</p><p class="small dim brk">{ask.files.join(', ')}{ask.count > 5 ? '…' : ''}</p>
    {#snippet foot()}<button class="btn" onclick={() => tell(api(`/local/offers/${ask.id}/decline`, {}))}>{t('না', 'Decline')}</button><button class="btn" onclick={() => tell(api(`/local/offers/${ask.id}/always`, {}))}>{t('সব সময় গ্রহণ', 'Always accept')}</button><button class="btn main" onclick={() => tell(api(`/local/offers/${ask.id}/accept`, {}))}>{t('গ্রহণ করুন', 'Accept')}</button>{/snippet}
  </Modal>
{/if}
<style>
  .big { justify-content: flex-start; min-height: 52px } .qr { width: 220px; height: 220px; align-self: center; border-radius: 10px; background: #fff } .adr { background: var(--sink); border-radius: 10px; padding: 6px 6px 6px 14px } .adr b { overflow-wrap: anywhere } .brk { overflow-wrap: anywhere }
</style>
