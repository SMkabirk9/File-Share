<script>
  import { s, t, n, set, api, tell, pick, fail } from './store.svelte.js'
  import Switch from './Switch.svelte'
  const st = $derived(s.st), owner = $derived(s.me.owner)
  let name = $state('')
  $effect(() => { if (st) name = st.name })
  function lang(v) { if (owner) set({ lang: v }); else { s.lang = localStorage.lang = v } }
  function theme(v) { if (owner) set({ theme: v }); else { s.theme = localStorage.theme = v } }
  async function where() { const v = await pick('folder'); if (v[0]) set({ download_dir: v[0].path }) }
  const may = (id) => { const r = st.rights.find((x) => x.id === id); return r ? (r.write ? 'w' : 'r') : '' }
  const right = (id, name, v) => tell(api('/local/right', { id, name, write: v === '' ? null : v === 'w' }))
  const gone = $derived(owner ? st.rights.filter((r) => !known(r.id)) : [])
  let own = $state(null), adding = $state(false)
  if (s.me.owner && !s.st.phone) api('/local/printer').then((v) => (own = v), () => {})
  async function addPrinter() { adding = true; try { own = await api('/local/printer', {}) } catch (e) { fail(e) } adding = false }
  const MB = 1048576
  const known = (id) => s.peers.find((p) => p.id === id)
  const person = (id, name, what) => tell(api('/local/people', { id, name, what }))
</script>
{#snippet rights(id, name)}{#if !st.phone}<select class="field rt" aria-label={t(`${name} কী করতে পারবে`, `What ${name} may do`)} value={may(id)} onchange={(e) => right(id, name, e.target.value)}><option value="">{st.allow_write ? t('সবার মতো (বদলাতে পারে)', 'Like everyone (may change)') : t('সবার মতো (শুধু দেখা ও কপি)', 'Like everyone (view and copy)')}</option><option value="r">{t('শুধু দেখা ও কপি', 'View and copy only')}</option><option value="w">{t('বদলাতে ও মুছতেও পারবে', 'May change and delete too')}</option></select>{/if}{/snippet}
<div class="page"><div class="in">
  <h1>{t('সেটিংস', 'Settings')}</h1>
  <section class="sect"><div class="set">
    {#if owner}<div><label class="q"><span>{t('অন্যরা এই নামে দেখবে', 'Name others see')}</span><input class="field" bind:value={name} maxlength="40" onblur={() => name.trim() && name.trim() !== st.name && set({ name })} onkeydown={(e) => e.key === 'Enter' && e.target.blur()} /></label></div>{/if}
    <div class="two"><label class="q"><span>{t('ভাষা', 'Language')}</span><select class="field" value={s.lang} onchange={(e) => lang(e.target.value)}><option value="bn">বাংলা</option><option value="en">English</option></select></label>
      <label class="q"><span>{t('রং', 'Appearance')}</span><select class="field" value={s.theme} onchange={(e) => theme(e.target.value)}><option value="auto">{t('সিস্টেমের মতো', 'Same as system')}</option><option value="light">{t('আলো', 'Light')}</option><option value="dark">{t('গাঢ়', 'Dark')}</option><option value="glass">{t('গাঢ় ধূসর কাচ', 'Dark grey glass')}</option></select></label></div>
    {#if owner}
      <div class="row wrap"><div class="grow"><div>{t('কপি করা ফাইল এখানে জমা হয়', 'Copied files are kept in')}</div><div class="small dim brk">{st.download_dir}</div></div><button class="btn" onclick={() => tell(api('/local/open', {}))}>{t('খুলুন', 'Open')}</button>{#if !st.phone}<button class="btn" onclick={where}>{t('বদলান', 'Change')}</button>{/if}</div>
      <div><label class="q"><span>{t('কেউ ফাইল পাঠালে', 'When someone sends files')}</span><select class="field" value={st.receive} onchange={(e) => set({ receive: e.target.value })}><option value="ask">{t('প্রতিবার আমাকে জিজ্ঞাসা করবে', 'Ask me every time')}</option><option value="auto">{t('নিজে থেকেই গ্রহণ করবে', 'Accept by itself')}</option><option value="off">{t('কিছু গ্রহণ করবে না', 'Accept nothing')}</option></select></label></div>
      <Switch label={t('ফোন ও ব্রাউজার দিয়ে ঢোকা', 'Access from phone browsers')} note={t('বন্ধ করলে শুধু Filezy ইনস্টল করা ডিভাইস ঢুকতে পারবে।', 'When off, only devices with Filezy installed can connect.')} on={st.allow_browser} change={(v) => set({ allow_browser: v })} />
      <div><label class="q"><span>{t('কপির সর্বোচ্চ গতি', 'Highest copy speed')}</span><select class="field" value={String(st.limit)} onchange={(e) => set({ limit: Number(e.target.value) })}><option value="0">{t('কোনো সীমা নেই, যত দ্রুত সম্ভব', 'No limit, as fast as possible')}</option>{#each [1, 2, 5, 10, 20, 50] as x (x)}<option value={String(x * MB)}>{t(`সেকেন্ডে ${n(x)} MB`, `${x} MB a second`)}</option>{/each}</select></label><p class="small dim">{t('বড় কপি চলার সময় ইন্টারনেট বা অন্য কাজ ধীর হয়ে গেলে সীমা দিন। আসা ও যাওয়া দুটোতেই লাগে।', 'Set one if big copies slow down the internet or other work. It counts for both directions.')}</p></div>
      {#if !st.phone}<Switch label={t('পিসি চালু হলে Filezy-ও চালু হবে', 'Start Filezy with the PC')} note={t('ব্যাকগ্রাউন্ডে থাকে, তাই অন্যরা সব সময় এই পিসি দেখতে পায়।', 'Runs in the background so others can always see this PC.')} on={st.autostart} change={(v) => set({ autostart: v })} />{/if}
      {#if own?.can}<div class="row wrap"><div class="grow"><div>{t('যেকোনো প্রোগ্রাম থেকে প্রিন্ট', 'Print from any program')}</div><div class="small dim">{t('Word, Chrome বা অন্য যেকোনো প্রোগ্রামের প্রিন্ট তালিকায় “Filezy” বেছে নিন। তারপর নেটওয়ার্কের কোন প্রিন্টারে ছাপবে, Filezy জিজ্ঞেস করবে।', 'Choose “Filezy” in the print list of Word, Chrome or any other program. Filezy then asks which printer of the network to use.')}</div></div>{#if own.on}<span class="small">{t('চালু আছে', 'On')}</span>{:else}<button class="btn" disabled={adding} onclick={addPrinter}>{adding ? t('যোগ হচ্ছে…', 'Adding…') : t('প্রিন্টার যোগ করুন', 'Add the printer')}</button>{/if}</div>{/if}
      <Switch label={t('নতুন সংস্করণ এলে জানাবে', 'Tell me about new versions')} note={t('দিনে একবার GitHub-এ দেখে। নিজে থেকে কিছু নামায় না, আপনার কোনো তথ্যও পাঠায় না।', 'Looks at GitHub once a day. It downloads nothing by itself and sends nothing about you.')} on={st.updates} change={(v) => set({ updates: v })} />
    {/if}
  </div></section>
  {#if owner}
    <section class="sect"><h2>{t('ডিভাইসের অনুমতি', 'Device permissions')}</h2><div class="set">
      {#each s.peers.filter((p) => !st.blocked.some((b) => b.id === p.id)) as p (p.id)}{@const tr = st.trusted.some((x) => x.id === p.id)}<div class="row wrap"><div class="grow"><div class="cut">{p.name}</div><div class="small dim">{p.ip}{tr ? t(', ফাইল নিজে থেকে গ্রহণ হয়', ', files are accepted by themselves') : ''}</div></div>{@render rights(p.id, p.name)}<button class="btn" onclick={() => person(p.id, p.name, tr ? 'untrust' : 'trust')}>{tr ? t('জিজ্ঞাসা করে নিন', 'Ask first') : t('সব সময় গ্রহণ', 'Always accept')}</button><button class="btn danger" onclick={() => person(p.id, p.name, 'block')}>{t('ব্লক করুন', 'Block')}</button></div>{/each}
      {#each gone as r (r.id)}<div class="row wrap"><div class="grow"><div class="cut">{r.name}</div><div class="small dim">{t('এখন বন্ধ', 'Off now')}</div></div>{@render rights(r.id, r.name)}</div>{/each}
      {#each st.blocked as b (b.id)}<div class="row"><div class="grow"><div class="cut">{b.name || b.id}</div><div class="small bad">{t('ব্লক করা', 'Blocked')}</div></div><button class="btn" onclick={() => person(b.id, '', 'unblock')}>{t('ব্লক তুলে নিন', 'Unblock')}</button></div>{/each}
      {#each st.trusted.filter((x) => !known(x.id)) as b (b.id)}<div class="row"><div class="grow cut">{b.name}</div><button class="btn" onclick={() => person(b.id, '', 'untrust')}>{t('জিজ্ঞাসা করে নিন', 'Ask first')}</button></div>{/each}
      {#each st.manual as a (a)}<div class="row"><div class="grow"><div>{a}</div><div class="small dim">{t('ঠিকানা দিয়ে যোগ করা', 'Added by address')}</div></div><button class="btn" onclick={() => tell(api('/local/add', { addr: a, remove: true }))}>{t('সরান', 'Remove')}</button></div>{/each}
      <div class="row wrap"><button class="btn" onclick={() => (s.dlg = { k: 'add' })}>{t('ঠিকানা দিয়ে ডিভাইস যোগ করুন', 'Add a device by address')}</button>{#if st.sessions.length}<button class="btn" onclick={() => person('', '', 'signout')}>{t(`পাসওয়ার্ড দিয়ে ঢোকা ${n(st.sessions.length)}টি ডিভাইসকে বের করে দিন`, `Sign out ${st.sessions.length} devices`)}</button>{/if}</div>
    </div></section>
  {/if}
  <p class="small dim">Filezy {s.me.version}{#if owner && st.newer}, <a href={st.newer.url} target="_blank" rel="noopener noreferrer">{t(`নতুন ${st.newer.version} এসেছে`, `${st.newer.version} is out`)}</a>{/if}</p>
</div></div>
<style>
  .rt { width: auto; max-width: 260px; min-height: 40px }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px } .brk { overflow-wrap: anywhere }
</style>
