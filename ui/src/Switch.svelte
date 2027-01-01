<script>
  let { on, change, label, note = '' } = $props()
  const id = 's' + Math.random().toString(36).slice(2)
</script>
<div class="row">
  <div class="grow"><div {id}>{label}</div>{#if note}<div class="small dim">{note}</div>{/if}</div>
  <button class="sw" role="switch" aria-checked={!!on} aria-labelledby={id} onclick={() => change(!on)}></button>
</div>
