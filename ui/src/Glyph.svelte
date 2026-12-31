<script>
  // A device drawn by how it is shared: a lit screen is open, a half-lit one is limited, a dark one needs a password.
  let { p, w = 44 } = $props()
  const phone = $derived(p.os === 'android')
  const mode = $derived(p.locked ? 'locked' : p.mode === 'password' ? 'open' : p.mode)
</script>
<svg width={w} height={w} viewBox="0 0 48 48" fill="none" aria-hidden="true">
  {#if phone}
    <rect x="14" y="4" width="20" height="40" rx="4.5" fill="var(--glyph,#23423a)"/>
    <rect x="16.5" y="8" width="15" height="30" rx="1.5" fill={mode === 'unset' ? '#5d726c' : '#8fd8c2'}/>
    <path d="M22 41h4" stroke="#8fd8c2" stroke-width="1.6" stroke-linecap="round"/>
  {:else}
    <rect x="4" y="7" width="40" height="28" rx="4" fill="var(--glyph,#23423a)"/>
    <path d="M19 35h10l1.5 6h-13z" fill="var(--glyph,#23423a)"/><path d="M14 42h20" stroke="var(--glyph,#23423a)" stroke-width="3" stroke-linecap="round"/>
    {#if mode === 'open'}<rect x="7" y="10" width="34" height="22" rx="1.5" fill="#8fd8c2"/>
    {:else if mode === 'limited'}<rect x="7" y="10" width="34" height="22" rx="1.5" fill="#46685e"/><path d="M14 16h7l2.5 2.5H34V28H14z" fill="#8fd8c2"/>
    {:else if mode === 'locked'}<rect x="18" y="20" width="12" height="9" rx="1.8" fill="#f3b63a"/><path d="M20.5 20v-2.5a3.5 3.5 0 0 1 7 0V20" stroke="#f3b63a" stroke-width="2.2"/>
    {:else}<rect x="7" y="10" width="34" height="22" rx="1.5" fill="#46685e"/>{/if}
  {/if}
</svg>
