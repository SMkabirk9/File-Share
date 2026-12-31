<script>
  import { onMount } from 'svelte'
  import { s, t, api, set, fail } from './store.svelte.js'
  let v = $state(null)
  const load = () => api('/local/printers').then((x) => (v = x)).catch(fail)
  onMount(load)
  const flip = (p) => set({ printers: s.st.printers.includes(p) ? s.st.printers.filter((x) => x !== p) : [...s.st.printers, p] })
</script>
<div class="set">
  {#if !v}<div class="dim">{t('প্রিন্টার খোঁজা হচ্ছে…', 'Looking for printers…')}</div>
  {:else}{#each v as p (p.name)}<div class="row"><div class="grow"><div class="cut">{p.name}</div><div class="small dim">{p.virtual ? t('কাগজে নয়, ফাইলে সেভ করে', 'Saves to a file, not on paper') : p.offline ? t('এখন বন্ধ বা সংযোগ নেই', 'Off or not connected') : [p.default ? t('প্রধান প্রিন্টার', 'Default printer') : '', p.color ? t('রঙিন', 'Colour') : t('সাদা-কালো', 'Black and white'), p.duplex ? t('দুই পাশে ছাপে', 'prints both sides') : ''].filter(Boolean).join(', ')}</div></div><button class="sw" role="switch" aria-checked={s.st.printers.includes(p.name)} aria-label={t(`${p.name} শেয়ার করুন`, `Share ${p.name}`)} onclick={() => flip(p.name)}></button></div>{:else}<div class="dim">{t('এই পিসিতে কোনো প্রিন্টার যোগ করা নেই। উইন্ডোজে প্রিন্টার যোগ করলে এখানে দেখা যাবে।', 'No printer is installed on this PC. Add one in Windows and it appears here.')}</div>{/each}
    <div><button class="btn" onclick={load}>{t('আবার খুঁজুন', 'Look again')}</button></div>{/if}
</div>
