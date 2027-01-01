<script>
  import { Check, People, User } from './icons.js'
  import { s, t } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  // `only` is null for everyone, or the list of chosen devices.
  let { only = $bindable(null) } = $props()
  // Devices that were chosen before but are switched off now stay on the list.
  const first = only || []
  const all = $derived([...s.peers, ...first.filter((k) => !s.peers.some((p) => p.id === k.id)).map((k) => ({ ...k, off: true, os: 'windows', mode: 'limited' }))])
  const has = (id) => only?.some((k) => k.id === id)
  const flip = (p) => (only = has(p.id) ? only.filter((k) => k.id !== p.id) : [...only, { id: p.id, name: p.name }])
</script>
<div class="two" role="radiogroup" aria-label={t('কে পাবে', 'Who gets it')}>
  <button role="radio" aria-checked={!only} class:on={!only} onclick={() => (only = null)}><People size={20} />{t('সবাই', 'Everyone')}</button>
  <button role="radio" aria-checked={!!only} class:on={only} onclick={() => (only = only || [...first])}><User size={20} />{t('নির্দিষ্ট ডিভাইস', 'Chosen devices')}</button>
</div>
{#if only}
  <div class="devs">{#each all as p (p.id)}<button class="dv" role="checkbox" aria-checked={!!has(p.id)} onclick={() => flip(p)}><span class="ck" class:on={has(p.id)}>{#if has(p.id)}<Check size={14} />{/if}</span><Glyph {p} w={30} /><span class="grow cut">{p.name}</span>{#if p.off}<span class="small dim">{t('এখন বন্ধ', 'Off now')}</span>{/if}</button>{:else}<p class="dim">{t('এখন কোনো ডিভাইস পাওয়া যাচ্ছে না।', 'No device can be reached now.')}</p>{/each}</div>
  <p class="small dim">{t('বাছাই করা ডিভাইসের Filezy অ্যাপ থেকেই শুধু এটি দেখা যাবে। বাকি ডিভাইস আর ব্রাউজার থেকে দেখা বা কপি করা যাবে না।', 'Only the Filezy app on the chosen devices sees it. Other devices and browsers can neither see nor copy it.')}</p>
  {#if s.st.phone}<p class="small dim">{t('একই ফাইল অন্য কোনো শেয়ার করা ফোল্ডারে থাকলে সেখান থেকে দেখা যাবে।', 'If the same file is also inside another shared folder, it can be seen there.')}</p>{/if}
{/if}
<style>
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px } .two button { display: flex; align-items: center; gap: 10px; padding: 12px 14px; border: 1.5px solid var(--line); border-radius: 10px; color: var(--ink-2) } .two .on { border-color: var(--accent); background: var(--tint); color: var(--ink); font-weight: 600 }
  .devs { max-height: 260px; overflow: auto; border: 1px solid var(--line); border-radius: 10px } .dv { display: flex; align-items: center; gap: 12px; width: 100%; padding: 8px 14px; text-align: left } .dv + .dv { border-top: 1px solid var(--line) } .dv:hover { background: var(--sink) } .devs p { padding: 14px }
</style>
