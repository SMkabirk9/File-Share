<script>
  import { Clock } from './icons.js'
  import { t, when } from './store.svelte.js'
  // `until` is undefined to leave it as it is, 0 for no end, or the second it ends.
  let { until = $bindable(), was } = $props()
  const now = Math.floor(Date.now() / 1000), night = new Date(); night.setHours(24, 0, 0, 0)
  const keep = was !== undefined
  let v = $state(was !== undefined ? 'keep' : '0')
  const set = () => (until = v === 'keep' ? undefined : v === '0' ? 0 : v === 'n' ? Math.floor(night / 1000) : now + Number(v))
  set()
</script>
<label class="row"><Clock size={20} /><span class="grow">{t('কতক্ষণ শেয়ার থাকবে?', 'For how long?')}</span>
  <select class="field" bind:value={v} onchange={set}>
    {#if keep}<option value="keep">{was > now ? t(`যেমন আছে (${when(was)} পর্যন্ত)`, `As it is (until ${when(was)})`) : t('যেমন আছে', 'As it is')}</option>{/if}
    <option value="0">{t('বন্ধ না করা পর্যন্ত', 'Until I stop it')}</option><option value="3600">{t('১ ঘণ্টা', '1 hour')}</option><option value="n">{t('আজ রাত ১২টা পর্যন্ত', 'Until midnight')}</option><option value="86400">{t('১ দিন', '1 day')}</option><option value="604800">{t('৭ দিন', '7 days')}</option>
  </select></label>
<style>select { width: auto; max-width: 62% } label { color: var(--ink) }</style>
