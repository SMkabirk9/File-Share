<script>
  import { onMount } from 'svelte'
  import { s, t, n, size, api, at, q, why, pick, Fault, canPrint } from './store.svelte.js'
  import Modal from './Modal.svelte'
  let { d } = $props()
  let src = $state(d.src || null), file = $state(null), list = $state(null), to = $state(''), o = $state({ copies: 1, color: 'auto', duplex: 'none', paper: 'A4', orient: 'auto', pages: '', scale: 'fit' })
  let err = $state(''), st = $state(''), job = ''
  const P = $derived(list?.find((x) => x.k === to)), name = $derived(file?.name || src?.name || '')
  const isPdf = $derived(!/\.(jpe?g|png|webp|bmp|gif|txt|log|csv)$/i.test(name)), text = $derived(/\.(txt|log|csv)$/i.test(name))
  onMount(async () => {
    const own = s.me.owner && s.st.printers.length ? [{ id: s.me.id, name: t('এই পিসি', 'This PC') }] : []
    const v = await Promise.all([...own, ...s.peers.filter((p) => p.printers)].map(async (p) => { try { return (await api(at(p.id, 'printers'))).map((x) => ({ ...x, k: p.id + '|' + x.name, id: p.id, pc: p.name })) } catch { return [] } }))
    list = v.flat()
    const last = localStorage.printer
    to = (list.find((x) => x.id === d.to) || list.find((x) => x.k === last) || list.find((x) => !x.offline && !x.virtual) || list[0])?.k || ''
  })
  async function choose() { const v = await pick('files'); if (v[0]) { src = { local: v[0].path, name: v[0].name }; err = canPrint(v[0].name) ? '' : why('kind') } }
  function chosen(e) { file = e.target.files[0] || null; err = file && !canPrint(file.name) ? why('kind') : '' }
  async function go() {
    err = ''; st = 'sending'
    const opts = { ...o, copies: String(o.copies), printer: P.name }
    try {
      localStorage.printer = to
      if (file) {
        const r = await fetch(at(P.id, 'print?' + new URLSearchParams({ ...opts, name: file.name })), { method: 'POST', headers: { 'x-fz': '1' }, body: file })
        const v = await r.json(); if (!r.ok) throw new Fault(v.error, v.info); job = v.id
      } else job = (await api('/x/print', { ...src, to: P.id, opts })).id
      for (;;) {
        const v = await api(at(P.id, `print/${job}`))
        if (v.state === 'error') throw new Fault(v.error, v.error)
        st = v.state
        if (v.state === 'done' || v.state === 'cancelled') return
        await new Promise((r) => setTimeout(r, 700))
      }
    } catch (e) { err = why(e); st = '' }
  }
  const says = $derived({ sending: t('ফাইল পাঠানো হচ্ছে…', 'Sending the file…'), queued: t('আগের প্রিন্ট শেষ হওয়ার অপেক্ষা…', 'Waiting for the job before it…'), converting: t('প্রিন্টের জন্য প্রস্তুত হচ্ছে…', 'Preparing for print…'), printing: t('প্রিন্টারে যাচ্ছে…', 'Going to the printer…'), done: t(`${P?.name}-এ প্রিন্ট পাঠানো হয়েছে।`, `Sent to ${P?.name}.`), cancelled: t('বাতিল করা হয়েছে', 'Cancelled') })
  const close = () => (s.dlg = null)
</script>
<Modal title={t('প্রিন্ট করুন', 'Print')}>
  {#if st}
    <p role="status" class="big">{says[st]}</p>
    {#if !['done', 'cancelled'].includes(st)}<p class="small dim">{t('এই জানালা বন্ধ করলেও প্রিন্ট চলবে।', 'Printing goes on if you close this.')}</p>{:else if st === 'done'}<p class="dim">{t(`কাগজ বের হবে “${P?.pc}”-এর প্রিন্টার থেকে।`, `The paper comes out at “${P?.pc}”.`)}</p>{/if}
  {:else if list && !list.length}
    <p>{t('নেটওয়ার্কে কোনো প্রিন্টার শেয়ার করা নেই। যে পিসিতে প্রিন্টার লাগানো, সেখানে Filezy-র “আমার শেয়ার” পাতায় প্রিন্টারটি চালু করুন।', 'No printer is shared on the network. On the PC with the printer, turn it on under “My shares” in Filezy.')}</p>
  {:else}
    {#if d.k === 'printfile'}
      {#if s.me.owner}<div class="row"><div class="grow cut">{name || t('কোনো ফাইল বাছাই হয়নি', 'No file chosen')}</div><button class="btn" onclick={choose}>{t('ফাইল বেছে নিন', 'Choose file')}</button></div>
      {:else}<label class="btn">{name || t('ফোন থেকে ফাইল বেছে নিন', 'Choose a file from the phone')}<input type="file" hidden onchange={chosen} accept=".pdf,.jpg,.jpeg,.png,.webp,.bmp,.gif,.txt,.csv,.doc,.docx,.xls,.xlsx,.ppt,.pptx,.odt,.rtf,image/*" /></label>{/if}
    {:else}<p class="dim cut">{name}</p>{/if}
    <label class="q"><span>{t('প্রিন্টার', 'Printer')}</span><select class="field" bind:value={to}>{#if !list}<option value="">{t('খোঁজা হচ্ছে…', 'Looking…')}</option>{/if}{#each list || [] as p (p.k)}<option value={p.k}>{p.name} ({p.pc}{p.offline ? t(', এখন বন্ধ', ', off now') : ''})</option>{/each}</select></label>
    {#if P?.offline}<p class="small bad">{t('প্রিন্টারটি এখন বন্ধ দেখাচ্ছে। চালু হলে প্রিন্ট বের হবে।', 'The printer seems to be off. It prints once it is on.')}</p>{/if}
    <div class="two">
      <label class="q"><span>{t('কপি', 'Copies')}</span><input class="field" type="number" min="1" max="99" bind:value={o.copies} /></label>
      <label class="q"><span>{t('কাগজ', 'Paper')}</span><select class="field" bind:value={o.paper}>{#each ['A4', 'Letter', 'Legal', 'A5', 'A3'] as x}<option>{x}</option>{/each}</select></label>
      <label class="q"><span>{t('রং', 'Colour')}</span><select class="field" bind:value={o.color} disabled={P && !P.color}><option value="auto">{t('প্রিন্টারের মতো', 'As the printer is set')}</option><option value="color">{t('রঙিন', 'Colour')}</option><option value="gray">{t('সাদা-কালো', 'Black and white')}</option></select></label>
      <label class="q"><span>{t('দিক', 'Orientation')}</span><select class="field" bind:value={o.orient}><option value="auto">{t('নিজে থেকে', 'Automatic')}</option><option value="portrait">{t('খাড়া', 'Portrait')}</option><option value="landscape">{t('আড়াআড়ি', 'Landscape')}</option></select></label>
      {#if isPdf}<label class="q"><span>{t('পাতা', 'Pages')}</span><input class="field" bind:value={o.pages} placeholder={t('সব, অথবা 1-3,5', 'All, or 1-3,5')} pattern="[0-9 ,\-]*" /></label>{/if}
      {#if isPdf || text}<label class="q"><span>{t('দুই পাশে', 'Both sides')}</span><select class="field" bind:value={o.duplex} disabled={P && !P.duplex}><option value="none">{t('এক পাশে', 'One side')}</option><option value="long">{t('দুই পাশে, লম্বা দিকে উল্টে', 'Both, flip on long edge')}</option><option value="short">{t('দুই পাশে, ছোট দিকে উল্টে', 'Both, flip on short edge')}</option></select></label>{/if}
    </div>
  {/if}
  {#if err}<p class="bad" role="alert">{err}</p>{/if}
  {#snippet foot()}
    {#if st === 'queued'}<button class="btn" onclick={() => api(at(P.id, `print/${job}`), {}, 'DELETE').catch(() => {})}>{t('প্রিন্ট বাতিল করুন', 'Cancel printing')}</button>{/if}
    <button class="btn" onclick={close}>{st || (list && !list.length) ? t('বন্ধ করুন', 'Close') : t('বাতিল', 'Cancel')}</button>
    {#if !st && !(list && !list.length)}<button class="btn main" disabled={!P || !name || !canPrint(name) || !(o.copies >= 1 && o.copies <= 99)} onclick={go}>{t('প্রিন্ট করুন', 'Print')}</button>{/if}
  {/snippet}
</Modal>
<style> .two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px } .big { font-size: 17px; font-weight: 600 } </style>
