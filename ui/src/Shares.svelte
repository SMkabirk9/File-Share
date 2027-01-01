<script>
  import { FolderPlus, FilePlus, X } from 'lucide-svelte'
  import { s, t, size, api, pick, tell } from './store.svelte.js'
  import Kind from './Kind.svelte'
  async function add(kind) { const v = await pick(kind); if (v.length) tell(api('/local/share', { items: v.map((x) => x.path) })) }
  const st = $derived(s.st)
</script>
<div class="set">
  {#each st.shares as x (x.id)}<div class="row"><Kind it={{ name: x.name, dir: x.dir }} /><div class="grow"><div class="cut">{x.name}</div>{#if !x.path.includes('://')}<div class="small dim cut">{x.path}</div>{/if}</div><button class="ico" onclick={() => tell(api('/local/share', { id: x.id }, 'DELETE'))} aria-label={t(`${x.name} শেয়ার বন্ধ করুন`, `Stop sharing ${x.name}`)} title={t('শেয়ার বন্ধ করুন', 'Stop sharing')}><X size={19} /></button></div>{/each}
  {#if !st.phone && st.mode !== 'open' && st.mode !== 'password'}{#each st.drives as d (d.serial)}<div class="row"><Kind it={{ name: d.name, kind: d.usb ? 'usb' : 'drive', dir: true }} /><div class="grow"><div class="cut">{d.name}</div><div class="small dim">{d.usb ? t('USB ড্রাইভ, ', 'USB drive, ') : t('পিসির ড্রাইভ, ', 'Drive of this PC, ')}{size(d.size)}</div></div><button class="sw" role="switch" aria-checked={d.shared} aria-label={t(`${d.name} শেয়ার করুন`, `Share ${d.name}`)} onclick={() => tell(api('/local/usb', { serial: d.serial, on: !d.shared, forget: d.shared }))}></button></div>{/each}{/if}
  <div class="row wrap"><button class="btn" onclick={() => add('folder')}><FolderPlus size={18} />{t('ফোল্ডার যোগ করুন', 'Add a folder')}</button><button class="btn" onclick={() => add('files')}><FilePlus size={18} />{st.phone ? t('ছবি, ভিডিও বা ফাইল যোগ করুন', 'Add photos, videos or files') : t('ফাইল যোগ করুন', 'Add files')}</button></div>
</div>
