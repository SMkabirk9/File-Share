<script>
  import { onMount } from 'svelte'
  import { FileUp, FolderUp, MessageSquareText, Copy, Check } from './icons.js'
  import { s, t, n, size, api, at, q, dev, why, fail, toast, set, pick, send, upload, tell, sorted } from './store.svelte.js'
  import Who from './Who.svelte'
  import Until from './Until.svelte'
  import Modal from './Modal.svelte'
  import Glyph from './Glyph.svelte'
  import Print from './Print.svelte'
  const d = $derived(s.dlg)
  let v = $state(''), err = $state(''), busy = $state(false), text = $state(false), seen, only = $state(null), until = $state(), to = $state([]), paths = $state([])
  let names = $state([])
  // On a phone a path says nothing; the name comes with the choice.
  const base = (p) => (names.length === 1 && names[0]) || (p.includes('://') ? t('এই ফাইল', 'this file') : p.split(/[\\/]/).filter(Boolean).pop() || p)
  $effect(() => { if (d !== seen) { seen = d; to = []; paths = d?.paths || []; names = d?.names || []; err = ''; busy = false; text = false; only = (d?.k === 'aud' ? d.items[0].only : d?.k === 'share' && d.paths.length === 1 ? s.st.shares.find((x) => x.path === d.paths[0])?.only : null) || null; v = d?.k === 'rename' ? d.it.name : '' } })
  const close = () => { s.dlg?.pick?.(''); s.dlg = null }
  async function run(f, done) { busy = true; err = ''; try { await f(); const th = s.dlg?.then; close(); if (done) toast(done); th?.() } catch (e) { err = why(e); busy = false } }
  async function files(kind) { const id = d.id, x = await pick(kind); if (x.length) { close(); send(id, x.map((y) => y.path)) } }
  function chosen(e) { const f = [...e.target.files]; if (f.length) { const id = d.id; close(); upload(id, f) } }
  const ask = $derived(s.me?.owner && s.route[0] !== 'moves' ? s.offers.find((o) => o.state === 'waiting') : null)
  let later = $state('')
  const clash = $derived(s.me?.owner && s.route[0] !== 'moves' ? s.jobs.find((j) => j.state === 'clash') : null)
  let aside = $state('')
  async function choose(kind) { const v = await pick(kind); paths = v.map((x) => x.path); names = v.map((x) => x.name) }
  const flip = (id) => (to = to.includes(id) ? to.filter((x) => x !== id) : [...to, id])
  const taken = (k, v) => (k === 1 ? t(`“${v[0]}” নামে আগে থেকেই একটি আছে`, `“${v[0]}” is already there`) : t(`${n(k)}টি ফাইল আগে থেকেই আছে`, `${k} files are already there`))
  const deliver = () => run(async () => { if (paths.length) await send(to, paths); else { for (const id of to) await api('/local/text', { peer: id, text: d.text || v }); toast(t('লেখা পাঠানো হয়েছে', 'Text sent')) } })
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
{:else if d?.k === 'share'}
  <Modal title={d.paths.length === 1 ? t(`“${base(d.paths[0])}” শেয়ার করবেন?`, `Share “${base(d.paths[0])}”?`) : t(`${n(d.paths.length)}টি জিনিস শেয়ার করবেন?`, `Share ${d.paths.length} items?`)}>
    {#if !d.paths[0].includes('://')}<p class="small dim brk">{#each d.paths.slice(0, 3) as p}{p}<br />{/each}{#if d.paths.length > 3}{t(`আরও ${n(d.paths.length - 3)}টি`, `and ${d.paths.length - 3} more`)}{/if}</p>{/if}
    {#key d}<Who bind:only /><Until bind:until />{/key}
    {#if !s.st.sharing}<p class="small amb">{t('ফাইল শেয়ারিং এখন বন্ধ আছে। চালু না করা পর্যন্ত কেউ এটি দেখতে পাবে না।', 'File sharing is off. Nobody sees this until you turn it on.')}</p>
    {:else if s.st.mode === 'password' && !s.st.phone}<p class="small dim">{t('এই পিসিতে পাসওয়ার্ড দেওয়া আছে, তাই দেখতে হলে তাদেরও পাসওয়ার্ড লাগবে।', 'This PC has a password, so they need it too.')}</p>{/if}{@render oops()}
    {#snippet foot()}{#if d.dropped}<button class="btn left" onclick={() => (s.dlg = { k: 'to', paths: d.paths, names })}>{t('শেয়ার না করে সরাসরি পাঠান', 'Send instead')}</button>{/if}{@render no()}<button class="btn main" disabled={busy || only?.length === 0} onclick={() => run(() => api('/local/share', { items: d.paths, only: only || [], until: until || 0 }), only ? t(`শেয়ার হয়েছে, পাবে: ${only.map((k) => k.name).join(', ')}`, `Shared with ${only.map((k) => k.name).join(', ')}`) : t('সবার সঙ্গে শেয়ার হয়েছে', 'Shared with everyone'))}>{t('শেয়ার করুন', 'Share')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'aud'}
  <Modal title={d.items.length === 1 ? t(`“${d.items[0].name}” কে পাবে?`, `Who gets “${d.items[0].name}”?`) : t(`${n(d.items.length)}টি জিনিস কে পাবে?`, `Who gets these ${d.items.length} items?`)}>
    {#key d}<Who bind:only /><Until bind:until was={d.items.length === 1 ? d.items[0].until : 0} />{/key}{@render oops()}
    {#snippet foot()}{@render no()}<button class="btn main" disabled={busy || only?.length === 0} onclick={() => run(() => api('/local/share', { ids: d.items.map((x) => x.id), only: only || [], until }, 'PUT'), t('বদলানো হয়েছে', 'Changed'))}>{t('ঠিক আছে', 'OK')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'to'}
  <Modal title={paths.length === 1 ? t(`“${base(paths[0])}” কোথায় পাঠাবেন?`, `Send “${base(paths[0])}” to…`) : paths.length ? t(`${n(paths.length)}টি জিনিস কোথায় পাঠাবেন?`, `Send ${paths.length} items to…`) : d.text || text ? t('লেখাটি কোথায় পাঠাবেন?', 'Send this text to…') : t('কী পাঠাবেন?', 'What will you send?')}>
    {#if !paths.length && !d.text && !text}<div class="col">
      <button class="btn big" onclick={() => choose('send')}><FileUp size={20} />{t('ফাইল বেছে নিন', 'Choose files')}</button>
      <button class="btn big" onclick={() => choose('sendfolder')}><FolderUp size={20} />{t('পুরো ফোল্ডার বেছে নিন', 'Choose a whole folder')}</button>
      <button class="btn big" onclick={() => { text = true; v = '' }}><MessageSquareText size={20} />{t('লেখা বা লিংক লিখুন', 'Write text or a link')}</button></div>
    {:else}
      {#if text}<textarea class="field" bind:value={v} aria-label={t('লেখা', 'Text')} placeholder={t('লেখা বা লিংক', 'Text or link')}></textarea>{/if}
      <div class="devs">{#each sorted().filter((p) => p.receive !== 'off') as p (p.id)}{@const on = to.includes(p.id)}<button class="dv" role="checkbox" aria-checked={on} onclick={() => flip(p.id)}><span class="ck" class:on>{#if on}<Check size={14} />{/if}</span><Glyph {p} w={30} /><span class="grow cut">{p.name}</span></button>{:else}<p class="dim">{t('এখন কোনো ডিভাইস পাওয়া যাচ্ছে না।', 'No device can be reached now.')}</p>{/each}</div>
      <p class="small dim">{t('একসাথে যত খুশি ডিভাইস বেছে নিতে পারেন।', 'Choose as many devices as you like.')}</p>
    {/if}{@render oops()}
    {#snippet foot()}{#if paths.length && d.dropped && !s.me.phone}<button class="btn left" onclick={() => (s.dlg = { k: 'share', paths, names, dropped: true })}>{t('না পাঠিয়ে শেয়ার করে রাখুন', 'Share instead')}</button>{/if}{@render no()}{#if paths.length || d.text || text}<button class="btn main" disabled={busy || !to.length || (!paths.length && !d.text && !v.trim())} onclick={deliver}>{to.length > 1 ? t(`${n(to.length)}টি ডিভাইসে পাঠান`, `Send to ${to.length} devices`) : t('পাঠান', 'Send')}</button>{/if}{/snippet}
  </Modal>
{:else if d?.k === 'taken'}
  <Modal title={taken(d.count, d.names)} close={close}>
    {#if d.count > 1}<p class="small dim brk">{d.names.join(', ')}{d.count > d.names.length ? '…' : ''}</p>{/if}<p>{t('নতুনগুলো নিয়ে কী করবেন?', 'What about the new ones?')}</p>
    {#snippet foot()}{#each [['skip', t('বাদ দিন', 'Skip')], ['replace', t('বদলে দিন', 'Replace')], ['both', t('দুটোই রাখুন', 'Keep both')]] as [k, a] (k)}<button class="btn" class:main={k === 'both'} onclick={() => { d.pick(k); s.dlg = null }}>{a}</button>{/each}{/snippet}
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
{:else if d?.k === 'empty'}
  <Modal title={t('শেয়ারের তালিকা খালি করবেন?', 'Clear the share list?')}>
    <p>{t(`${n(d.n)}টি জিনিসের শেয়ার বন্ধ হবে। আসল ফাইলগুলো একটাও মুছবে না, যেখানে আছে সেখানেই থাকবে।`, `${d.n} items stop being shared. No file is deleted; they all stay where they are.`)}</p>
    {#snippet foot()}{@render no()}<button class="btn main" onclick={() => { const f = d.then; close(); f() }}>{t('খালি করুন', 'Clear')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'forget'}
  <Modal title={t('ইতিহাস খালি করবেন?', 'Clear the history?')}>
    <p>{t('সব লাইন মুছে যাবে, আর ফেরানো যাবে না। কোনো ফাইল মুছবে না।', 'Every line is removed for good. No file is deleted.')}</p>
    {#snippet foot()}{@render no()}<button class="btn main" onclick={() => { const f = d.then; close(); f() }}>{t('খালি করুন', 'Clear')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'bin'}
  <Modal title={d.paths.length === 1 ? t(`“${d.paths[0].split(/[\\/]/).pop()}” মুছবেন?`, `Delete “${d.paths[0].split(/[\\/]/).pop()}”?`) : t(`${n(d.paths.length)}টি ফাইল বা ফোল্ডার মুছবেন?`, `Delete ${d.paths.length} files or folders?`)}>
    <p>{s.st.phone ? t('ফোনে রিসাইকেল বিন নেই, তাই এটি আর ফেরানো যাবে না।', 'A phone has no recycle bin, so this cannot be undone.') : t('আসল ফাইলটি এই পিসি থেকে মুছে রিসাইকেল বিনে যাবে। দরকার হলে সেখান থেকে ফেরানো যাবে।', 'The file itself is deleted from this PC and goes to the recycle bin, where it can be restored.')}</p>
    <p class="small dim brk">{#each d.paths.slice(0, 4) as p}{p}<br />{/each}{d.paths.length > 4 ? '…' : ''}</p>{@render oops()}
    {#snippet foot()}{@render no()}<button class="btn danger main" disabled={busy} onclick={() => run(async () => { const r = await api('/local/trash', { paths: d.paths }); if (r.left) toast(t(`${n(r.left)}টি মোছা যায়নি`, `${r.left} could not be deleted`), { bad: true }) }, t('মুছে ফেলা হয়েছে', 'Deleted'))}>{t('মুছুন', 'Delete')}</button>{/snippet}
  </Modal>
{:else if d?.k === 'print' || d?.k === 'printfile'}
  {#key d}<Print {d} />{/key}
{:else if clash && clash.id !== aside}
  <Modal title={taken(clash.taken_n, clash.taken)} close={() => (aside = clash.id)}>
    {#if clash.taken_n > 1}<p class="small dim brk">{clash.taken.join(', ')}{clash.taken_n > clash.taken.length ? '…' : ''}</p>{/if}
    <p class="small dim brk">{clash.get ? clash.dest : clash.peer_name}</p>
    <p>{clash.get && s.st.phone ? t('বদলে দিলে আগের ফাইলটি আর ফেরানো যাবে না।', 'Replacing removes the old file for good.') : t('বদলে দিলে আগের ফাইলটি রিসাইকেল বিনে যাবে।', 'Replacing moves the old file to the recycle bin.')}</p>
    {#snippet foot()}{#each [['skip', t('বাদ দিন', 'Skip')], ['replace', t('বদলে দিন', 'Replace')], ['both', t('দুটোই রাখুন', 'Keep both')]] as [k, a] (k)}<button class="btn" class:main={k === 'both'} onclick={() => tell(api(`/local/jobs/${clash.id}/${k}`, {}))}>{a}</button>{/each}{/snippet}
  </Modal>
{:else if ask && ask.id !== later}
  <Modal title={t(`${ask.name} ফাইল পাঠাতে চায়`, `${ask.name} wants to send files`)} close={() => (later = ask.id)}>
    <p>{t(`${n(ask.count)}টি ফাইল, মোট ${size(ask.total)}`, `${ask.count} files, ${size(ask.total)} in total`)}</p><p class="small dim brk">{ask.files.join(', ')}{ask.count > 5 ? '…' : ''}</p>
    {#snippet foot()}<button class="btn" onclick={() => tell(api(`/local/offers/${ask.id}/decline`, {}))}>{t('না', 'Decline')}</button><button class="btn" onclick={() => tell(api(`/local/offers/${ask.id}/always`, {}))}>{t('সব সময় গ্রহণ', 'Always accept')}</button><button class="btn main" onclick={() => tell(api(`/local/offers/${ask.id}/accept`, {}))}>{t('গ্রহণ করুন', 'Accept')}</button>{/snippet}
  </Modal>
{/if}
<style>
  .devs { max-height: 300px; overflow: auto; border: 1px solid var(--line); border-radius: 10px } .dv { display: flex; align-items: center; gap: 12px; width: 100%; padding: 8px 14px; text-align: left } .dv + .dv { border-top: 1px solid var(--line) } .dv:hover { background: var(--sink) } .devs p { padding: 14px }
  .big { justify-content: flex-start; min-height: 52px } .qr { width: 220px; height: 220px; align-self: center; border-radius: 10px; background: #fff } .adr { background: var(--sink); border-radius: 10px; padding: 6px 6px 6px 14px } .adr b { overflow-wrap: anywhere } .brk { overflow-wrap: anywhere }
</style>
