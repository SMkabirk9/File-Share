<script>
  import { Folder, File, FileText, FilePdf, FileImage, FileVideo, FileMusic, FileSpreadsheet, FileArchive, AppWindow, HardDrive, Usb, Person, Presentation } from './icons.js'
  import { KIND } from './store.svelte.js'
  let { it, w = 24 } = $props()
  const M = { image: FileImage, video: FileVideo, audio: FileMusic, pdf: FilePdf, text: FileText, doc: FileText, sheet: FileSpreadsheet, slides: Presentation, zip: FileArchive, app: AppWindow, file: File }
  const R = { drive: HardDrive, usb: Usb, home: Person }
  const I = $derived(R[it.kind] || (it.dir ? Folder : M[KIND(it.name)]))
</script>
<span class="k {R[it.kind] ? 'place' : it.dir ? 'dir' : KIND(it.name)}"><I size={w} /></span>
<style>
  /* Folders are solid, files are outlines. */
  .k { display: inline-flex; color: #6f807b } .place { color: var(--accent) } .dir { color: var(--folder) }
  .image { color: #8a4fb0 } .video { color: #b23f6a } .audio { color: #a15a00 } .pdf { color: #c0392b } .doc { color: #2a62b8 } .sheet { color: #1d7a44 } .slides { color: #c2561b } .zip { color: #7a6a2f } .app { color: #4b5d8a }
  :global([data-dark]) .k:not(.place, .dir) { filter: brightness(1.55) saturate(.8) }
  :global([data-glass]) .k:not(.place, .dir) { color: #c3c7cf; filter: none } :global([data-glass]) .pdf.k { color: #eaa9a1 } :global([data-glass]) .sheet.k { color: #a5d3b7 } :global([data-glass]) .doc.k { color: #a9c6ea } :global([data-glass]) .slides.k { color: #e3b999 }
</style>
