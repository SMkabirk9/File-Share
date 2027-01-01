<script>
  import { Pause, Play, X, FolderOpen, Copy, RotateCw, Printer, ArrowDown, ArrowUp, Trash2, History, Pulse } from './icons.js'
  import { s, t, n, size, when, left, api, tell, why, toast, go } from './store.svelte.js'
  const owner = $derived(s.me.owner)
  const act = (id, what) => tell(api(`/local/jobs/${id}/${what}`, {}))
  const say = (id, what) => tell(api(`/local/offers/${id}/${what}`, {}))
  const live = (j) => ['clash', 'queued', 'running', 'waiting', 'asking', 'paused'].includes(j.state)
  const now = $derived(s.jobs.filter(live)), past = $derived(s.jobs.filter((j) => !live(j)))
  const asks = $derived(s.offers.filter((o) => o.state === 'waiting')), coming = $derived(s.offers.filter((o) => o.state === 'accepted')), texts = $derived(s.offers.filter((o) => o.text && o.state !== 'waiting'))
  const prints = $derived(s.prints.filter((p) => !['done', 'cancelled'].includes(p.state)))
  function line(j) {
    if (j.state === 'clash') return j.taken_n === 1 ? t(`“${j.taken[0]}” নামে আগে থেকেই একটি আছে। কী করবেন?`, `“${j.taken[0]}” is already there. What now?`) : t(`${n(j.taken_n)}টি ফাইল আগে থেকেই আছে। কী করবেন?`, `${j.taken_n} files are already there. What now?`)
    if (j.state === 'queued') return t('অপেক্ষায় আছে', 'Waiting its turn')
    if (j.state === 'asking') return t(`${j.peer_name}-এর সম্মতির অপেক্ষা`, `Waiting for ${j.peer_name} to accept`)
    if (j.state === 'waiting') return t('সংযোগ নেই, ফিরে এলে নিজে থেকেই চলবে', 'No connection, continues by itself')
    if (j.state === 'paused') return t('থামানো আছে', 'Paused')
    if (j.state === 'error') return why(j.error)
    if (j.state === 'cancelled') return t('বাতিল করা হয়েছে', 'Cancelled')
    if (j.state === 'done' && !j.count) return t('আগেরগুলোই রাখা হয়েছে, নতুন কিছু নেওয়া হয়নি', 'The old ones were kept, nothing new was copied') + `, ${when(j.at)}`
    if (j.state === 'done') return (j.failed ? t(`${n(j.failed)}টি ফাইল বাদ পড়েছে: ${j.failed_names.join(', ')}`, `${j.failed} files left out: ${j.failed_names.join(', ')}`) : t(`${n(j.count)}টি ফাইল, ${size(j.total)}`, `${j.count} files, ${size(j.total)}`)) + `, ${when(j.at)}`
    if (!j.scanned) return t('ফাইল গোনা হচ্ছে…', 'Counting files…')
    return `${size(j.got)} / ${size(j.total)}` + (j.speed ? `, ${size(j.speed)}/s, ${left((j.total - j.got) / j.speed)}` : '')
  }
  async function clip(x) { try { await navigator.clipboard.writeText(x) } catch { const a = document.createElement('textarea'); a.value = x; document.body.append(a); a.select(); document.execCommand('copy'); a.remove() } toast(t('লেখাটি কপি হয়েছে', 'Text copied')) }
  const pst = $derived({ queued: t('অপেক্ষায় আছে', 'Waiting'), converting: t('প্রস্তুত হচ্ছে', 'Preparing'), printing: t('প্রিন্টারে যাচ্ছে', 'Going to the printer') })
</script>
{#snippet job(j)}
  <div class="row j" class:wrap={j.state === 'clash'}>
    <span class="dir" title={j.get ? t('আসছে', 'Incoming') : t('যাচ্ছে', 'Outgoing')}>{#if j.get}<ArrowDown size={19} />{:else}<ArrowUp size={19} />{/if}</span>
    <div class="grow">
      <div class="row nm"><b class="cut">{j.title}</b><span class="small dim who cut">{j.open ? t(`${j.peer_name} থেকে, শুধু খুলে দেখার জন্য`, `from ${j.peer_name}, only to open`) : j.get ? t(`${j.peer_name} থেকে`, `from ${j.peer_name}`) : t(`${j.peer_name}-এ`, `to ${j.peer_name}`)}</span></div>
      {#if live(j)}<div class="bar" class:wait={j.state !== 'running'} role="progressbar" aria-valuenow={j.total ? Math.floor((j.got / j.total) * 100) : 0} aria-valuemin="0" aria-valuemax="100" aria-label={j.title}><i style:width="{j.total ? (j.got / j.total) * 100 : 0}%"></i></div>{/if}
      <div class="small" class:bad={j.state === 'error' || j.failed} class:dim={j.state !== 'error' && !j.failed}>{line(j)}</div>
    </div>
    {#if j.state === 'clash'}{#each [['skip', t('বাদ দিন', 'Skip')], ['replace', t('বদলে দিন', 'Replace')], ['both', t('দুটোই রাখুন', 'Keep both')]] as [k, a] (k)}<button class="btn" onclick={() => act(j.id, k)}>{a}</button>{/each}{/if}
    {#if ['running', 'waiting', 'queued'].includes(j.state)}<button class="ico" onclick={() => act(j.id, 'pause')} aria-label={t('থামান', 'Pause')} title={t('থামান', 'Pause')}><Pause size={19} /></button>{/if}
    {#if j.state === 'paused'}<button class="ico" onclick={() => act(j.id, 'resume')} aria-label={t('চালান', 'Resume')} title={t('চালান', 'Resume')}><Play size={19} /></button>{/if}
    {#if j.state === 'error' || j.state === 'cancelled' || (j.state === 'done' && j.failed)}<button class="ico" onclick={() => act(j.id, 'retry')} aria-label={t('আবার চেষ্টা করুন', 'Try again')} title={t('আবার চেষ্টা করুন', 'Try again')}><RotateCw size={18} /></button>{/if}
    {#if j.state === 'done' && j.get}<button class="ico" onclick={() => tell(api('/local/open', { path: j.dest }))} aria-label={t('ফোল্ডার খুলুন', 'Open folder')} title={t('ফোল্ডার খুলুন', 'Open folder')}><FolderOpen size={19} /></button>{/if}
    <button class="ico" onclick={() => act(j.id, live(j) ? 'cancel' : 'remove')} aria-label={live(j) ? t('বাতিল করুন', 'Cancel') : t('তালিকা থেকে সরান', 'Remove from list')} title={live(j) ? t('বাতিল করুন', 'Cancel') : t('তালিকা থেকে সরান', 'Remove from list')}><X size={19} /></button>
  </div>
{/snippet}
<div class="page"><div class="in">
  <div class="row"><h1 class="grow">{owner ? t('আদান-প্রদান', 'Transfers') : t('পাঠানো ফাইল', 'Sent files')}</h1>{#if owner}<button class="btn" onclick={() => go('live')}><Pulse size={18} />{t('লাইভ', 'Live')}</button><button class="btn" onclick={() => go('history')}><History size={18} />{t('ইতিহাস', 'History')}</button>{/if}</div>
  {#if asks.length}<section class="sect">
    {#each asks as o (o.id)}<div class="ask">
      <div><b>{t(`${o.name} আপনাকে ${n(o.count)}টি ফাইল পাঠাতে চায় (${size(o.total)})`, `${o.name} wants to send you ${o.count} files (${size(o.total)})`)}</b><div class="small cut">{o.files.join(', ')}{o.count > 5 ? '…' : ''}</div></div>
      <div class="row wrap"><button class="btn main" onclick={() => say(o.id, 'accept')}>{t('গ্রহণ করুন', 'Accept')}</button><button class="btn" onclick={() => say(o.id, 'decline')}>{t('না', 'Decline')}</button>
        <button class="btn" onclick={() => say(o.id, 'always')}>{t('সব সময় গ্রহণ করুন', 'Always accept from this device')}</button></div>
    </div>{/each}
  </section>{/if}
  {#if now.length || coming.length || prints.length || s.up.length}<section class="sect"><h2>{t('এখন চলছে', 'In progress')}</h2><div class="set">
    {#each now as j (j.id)}{@render job(j)}{/each}
    {#each coming as o (o.id)}<div class="row j"><span class="dir"><ArrowDown size={19} /></span><div class="grow"><div class="row nm"><b class="cut">{o.files[0]}{o.count > 1 ? ` +${n(o.count - 1)}` : ''}</b><span class="small dim who cut">{t(`${o.name} থেকে`, `from ${o.name}`)}</span></div><div class="bar"><i style:width="{o.total ? (o.got / o.total) * 100 : 100}%"></i></div><div class="small dim">{size(o.got)} / {size(o.total)}</div></div>
      <button class="ico" onclick={() => say(o.id, 'remove')} aria-label={t('বাতিল করুন', 'Cancel')}><X size={19} /></button></div>{/each}
    {#each prints as p (p.id)}<div class="row j"><span class="dir"><Printer size={19} /></span><div class="grow"><div class="row nm"><b class="cut">{p.name}</b><span class="small dim who cut">{p.who}</span></div><div class="small" class:bad={p.state === 'error'} class:dim={p.state !== 'error'}>{p.printer}: {p.state === 'error' ? why(p.error) : pst[p.state]}</div></div>
      {#if p.state === 'queued'}<button class="ico" onclick={() => tell(api(`/x/p/${s.me.id}/print/${p.id}`, {}, 'DELETE'))} aria-label={t('বাতিল করুন', 'Cancel')}><X size={19} /></button>{/if}</div>{/each}
    {#each s.up as u (u.id)}<div class="row j"><span class="dir"><ArrowUp size={19} /></span><div class="grow"><div class="row nm"><b class="cut">{u.name}</b><span class="small dim who cut">{t(`${u.to}-এ`, `to ${u.to}`)}</span></div><div class="bar" class:wait={u.state === 'asking'}><i style:width="{u.total ? (u.got / u.total) * 100 : 0}%"></i></div>
      <div class="small" class:bad={u.error} class:dim={!u.error}>{u.error || { asking: t(`${u.to}-এর সম্মতির অপেক্ষা`, `Waiting for ${u.to} to accept`), running: `${size(u.got)} / ${size(u.total)}. ${t('শেষ না হওয়া পর্যন্ত এই পাতা খোলা রাখুন', 'Keep this page open until it ends')}`, done: t('পাঠানো হয়েছে', 'Sent'), cancelled: t('বাতিল করা হয়েছে', 'Cancelled') }[u.state]}</div></div>
      <button class="ico" onclick={() => { if (['asking', 'running'].includes(u.state)) u.state = 'cancelled'; else s.up = s.up.filter((x) => x.id !== u.id) }} aria-label={t('বাতিল করুন', 'Cancel')}><X size={19} /></button></div>{/each}
  </div></section>{/if}
  {#if texts.length}<section class="sect"><h2>{t('আসা লেখা', 'Received texts')}</h2><div class="set">
    {#each texts as o (o.id)}<div class="row"><div class="grow"><div class="txt">{o.text}</div><div class="small dim">{o.name}, {when(o.at)}</div></div>
      {#if /^https?:\/\/\S+$/.test(o.text.trim())}<a class="btn" href={o.text.trim()} target="_blank" rel="noopener noreferrer">{t('লিংক খুলুন', 'Open link')}</a>{/if}
      <button class="ico" onclick={() => clip(o.text)} aria-label={t('লেখা কপি করুন', 'Copy text')} title={t('লেখা কপি করুন', 'Copy text')}><Copy size={18} /></button><button class="ico" onclick={() => say(o.id, 'remove')} aria-label={t('সরান', 'Remove')} title={t('সরান', 'Remove')}><Trash2 size={18} /></button></div>{/each}
  </div></section>{/if}
  {#if past.length}<section class="sect"><div class="row"><h2 class="grow">{t('আগের', 'Earlier')}</h2><button class="btn" onclick={() => tell(api('/local/jobs/clear', {}))}>{t('তালিকা খালি করুন', 'Clear list')}</button></div><div class="set">{#each past as j (j.id)}{@render job(j)}{/each}</div></section>{/if}
  {#if !s.jobs.length && !s.offers.length && !s.up.length && !prints.length}<div class="none"><h2>{t('এখন কিছু চলছে না', 'Nothing is moving')}</h2><p class="dim">{owner ? t('কোনো ডিভাইস খুলে ফাইল বেছে নিয়ে কপি চাপুন। এখানে গতি আর বাকি সময় দেখা যাবে।', 'Open a device, select files and press copy. Speed and remaining time appear here.') : t('কোনো ডিভাইসের পাশে পাঠানোর বোতাম চাপলে এই ফোন থেকে ফাইল পাঠাতে পারবেন।', 'Press the send button beside a device to send files from this phone.')}</p></div>{/if}
</div></div>
<style>
  .j { gap: 10px; padding-right: 8px } .nm { gap: 10px; align-items: baseline } .nm b { flex: 0 1 auto } .who { flex: 1 1 auto } .bar { margin: 5px 0 4px }
  .dir { width: 36px; height: 36px; border-radius: 10px; background: var(--sink); display: grid; place-items: center; color: var(--accent) }
  .ask { background: var(--amber-soft); border: 1.5px solid var(--amber); border-radius: 12px; padding: 16px 18px; display: flex; flex-direction: column; gap: 12px }
  .txt { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 160px; overflow: auto }
  .none { padding: 34px 28px; border: 1px dashed var(--ink-3); border-radius: 14px; background: var(--panel); display: flex; flex-direction: column; gap: 8px }
</style>
