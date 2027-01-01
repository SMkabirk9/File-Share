<script>
  import { onMount } from 'svelte'
  import { s } from './store.svelte.js'
  let { title, children, foot, close = () => (s.dlg = null) } = $props()
  let el
  onMount(() => {
    const was = document.activeElement
    ;(el.querySelector('[autofocus],input,textarea') || el).focus()
    return () => was?.focus?.()
  })
  function key(e) {
    if (e.key === 'Escape') { e.stopPropagation(); close() }
    if (e.key !== 'Tab') return
    const f = [...el.querySelectorAll('button:not(:disabled),input,select,textarea,a[href]')]
    if (!f.length) return
    if (e.shiftKey && (document.activeElement === f[0] || document.activeElement === el)) { e.preventDefault(); f[f.length - 1].focus() }
    else if (!e.shiftKey && document.activeElement === f[f.length - 1]) { e.preventDefault(); f[0].focus() }
  }
</script>
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="veil" onmousedown={(e) => e.target === e.currentTarget && close()} onkeydown={key}>
  <div class="box" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" bind:this={el}>
    <h2>{title}</h2>
    {@render children()}
    {#if foot}<div class="foot">{@render foot()}</div>{/if}
  </div>
</div>
