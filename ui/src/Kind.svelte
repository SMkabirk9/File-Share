<script>
  import { Folder, File, FileText, FilePdf, FileImage, FileVideo, FileMusic, FileSpreadsheet, FileArchive, AppWindow, HardDrive, Usb, Person, Presentation } from './icons.js'
  import { KIND } from './store.svelte.js'
  let { it, w = 24 } = $props()
  const M = { image: FileImage, video: FileVideo, audio: FileMusic, pdf: FilePdf, text: FileText, doc: FileText, sheet: FileSpreadsheet, slides: Presentation, zip: FileArchive, app: AppWindow, file: File }
  const R = { drive: HardDrive, usb: Usb, home: Person }
  const I = $derived(R[it.kind] || (it.dir ? Folder : M[KIND(it.name)]))
</script>
<span class="k {R[it.kind] || it.dir ? 'dir' : KIND(it.name)}"><I size={w} /></span>
<style>
  /* One quiet family: folders are solid, files are outlines with just enough tint to tell them apart. */
  .k { display: inline-flex; color: #5c6068 } .dir { color: #6a6e77 } .pdf { color: #9c3d34 } .sheet { color: #2f6b48 } .doc { color: #385f95 } .slides { color: #8f4f26 }
  :global([data-dark]) .k { color: #b9bcc3 } :global([data-dark]) .dir { color: #c9ccd2 } :global([data-dark]) .pdf { color: #e0a199 } :global([data-dark]) .sheet { color: #9fcbb0 } :global([data-dark]) .doc { color: #a3bfe2 } :global([data-dark]) .slides { color: #dcb394 }
</style>
