<script>
  import { Play } from './icons.js'
  import { at, q, url, KIND } from './store.svelte.js'
  import Kind from './Kind.svelte'
  // A small picture made by the device that has the file. Without one: the picture itself if it is not big, or the icon.
  let { id, it } = $props()
  const k = $derived(KIND(it.name))
  let step = $state(0)
  const src = $derived(step ? url(id, it) : at(id, `thumb?root=${q(it.root)}&path=${q(it.path)}&t=${it.mtime || 0}`))
  const no = () => (step = step || k !== 'image' || it.size >= 25e6 ? 2 : 1)
</script>
{#if step < 2}<span class="t"><img loading="lazy" decoding="async" alt="" {src} onerror={no} />{#if k === 'video'}<span class="p"><Play size={18} /></span>{/if}</span>{:else}<span class="ic"><Kind {it} w={52} /></span>{/if}
<style>
  .t { position: relative; width: 100%; height: 90px } img { width: 100%; height: 100%; object-fit: cover; border-radius: 8px; background: var(--sink); display: block } .ic { height: 90px; display: grid; place-items: center }
  .p { position: absolute; inset: auto auto 6px 6px; width: 28px; height: 28px; border-radius: 50%; background: rgba(20, 21, 24, .72); color: #fff; display: grid; place-items: center }
</style>
