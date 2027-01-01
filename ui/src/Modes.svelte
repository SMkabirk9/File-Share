<script>
  import { t } from './store.svelte.js'
  import Glyph from './Glyph.svelte'
  let { value, choose } = $props()
  const all = $derived([
    ['open', t('সবার জন্য খোলা', 'Open to everyone'), t('নেটওয়ার্কের সবাই এই পিসির সব ড্রাইভ, ডেস্কটপ ও ফাইল দেখতে ও কপি করতে পারবে।', 'Everyone on the network can view and copy all drives, the desktop and every file.')],
    ['limited', t('শুধু যা বেছে দেব', 'Only what I choose'), t('আপনি যে ফোল্ডার বা ড্রাইভ বেছে দেবেন, শুধু সেটুকুই অন্যরা দেখবে।', 'Others see only the folders or drives you pick.')],
    ['password', t('পাসওয়ার্ড দিয়ে সব খোলা', 'Everything, with a password'), t('পাসওয়ার্ড জানলে পুরো পিসি দেখা যাবে। না জানলে কিছুই না।', 'With the password the whole PC is visible. Without it, nothing.')],
  ])
</script>
<div class="m" role="radiogroup" aria-label={t('এই পিসি কে দেখতে পারবে', 'Who can see this PC')}>
  {#each all as [k, a, b]}
    <button role="radio" aria-checked={value === k} class:on={value === k} onclick={() => choose(k)}><Glyph p={{ os: 'windows', mode: k, locked: k === 'password' }} w={60} /><b>{a}</b><span class="small dim">{b}</span></button>
  {/each}
</div>
<style>
  .m { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
  button { display: flex; flex-direction: column; gap: 6px; padding: 18px; border-radius: 14px; border: 1.5px solid var(--line); background: var(--panel); box-shadow: var(--hi) } button:hover { border-color: var(--ink-3) } .on, .on:hover { border-color: var(--accent); background: var(--tint); box-shadow: inset 0 0 0 1px var(--accent) } b { font-size: 16px; line-height: 1.35 }
  @media (max-width: 700px) { .m { grid-template-columns: 1fr } }
</style>
