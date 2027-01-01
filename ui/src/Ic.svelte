<script>
  let { svg, size = 20, label } = $props()
  const box = $derived(svg.match(/viewBox="([^"]+)"/)[1]), inner = $derived(svg.replace(/^<svg[^>]*>|<\/svg>\s*$/g, ''))
</script>
<svg width={size} height={size} viewBox={box} fill="currentColor" role={label ? 'img' : null} aria-label={label} aria-hidden={label ? null : 'true'}>{@html inner}</svg>
