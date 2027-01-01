<script>
  import { Folder, File, FileText, FileImage, FileVideo, FileMusic, FileSpreadsheet, FileArchive, AppWindow, HardDrive, Usb, House, Presentation } from 'lucide-svelte'
  import { KIND } from './store.svelte.js'
  let { it, w = 24 } = $props()
  const M = { image: [FileImage, '#8a4fb0'], video: [FileVideo, '#b23f6a'], audio: [FileMusic, '#a15a00'], pdf: [FileText, '#c0392b'], text: [FileText, '#5b6d67'], doc: [FileText, '#2a62b8'], sheet: [FileSpreadsheet, '#1d7a44'], slides: [Presentation, '#c2561b'], zip: [FileArchive, '#7a6a2f'], app: [AppWindow, '#4b5d8a'], file: [File, '#6f807b'] }
  const R = { drive: HardDrive, usb: Usb, home: House }
  const I = $derived(R[it.kind] || (it.dir ? Folder : M[KIND(it.name)][0]))
  const c = $derived(R[it.kind] ? 'var(--pine)' : it.dir ? '#d99a1c' : M[KIND(it.name)][1])
</script>
<span class="k" style:color={c}><I size={w} strokeWidth={1.7} fill={it.dir && !R[it.kind] ? '#f3b63a55' : 'none'} /></span>
<style>
  .k { display: inline-flex } :global([data-dark]) .k { filter: brightness(1.55) saturate(.8) }
</style>
