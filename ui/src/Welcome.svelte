<script>
  import { s, t, set, why } from './store.svelte.js'
  import Modes from './Modes.svelte'
  import Shares from './Shares.svelte'
  import Printers from './Printers.svelte'
  const st = $derived(s.st), phone = $derived(st.phone)
  let step = $state(0), name = $state(s.st.name), mode = $state('limited'), pw = $state(''), busy = $state(false)
  const last = $derived(phone ? 1 : 2)
  async function next() {
    if (step === 0) { if (name.trim() !== st.name && !(await set({ name }))) return; step = 1; return }
    if (step < last) { step++; return }
    busy = true
    await set(phone ? { mode: 'limited' } : mode === 'password' ? { mode, password: pw } : { mode })
    busy = false
  }
</script>
<div class="w"><div class="c">
  <div class="row"><img src="/icon.svg" alt="" width="44" height="44" /><b class="lg grow">Filezy</b><select class="field ln" value={s.lang} aria-label="Language" onchange={(e) => set({ lang: e.target.value })}><option value="bn">বাংলা</option><option value="en">English</option></select></div>
  {#if step === 0}
    <h1>{phone ? t('এই ফোনকে অন্যরা কী নামে দেখবে?', 'What should others call this phone?') : t('এই পিসিকে অন্যরা কী নামে দেখবে?', 'What should others call this PC?')}</h1>
    <p class="dim">{t('একই Wi-Fi বা কেবলে থাকা Filezy ডিভাইসগুলো একে অন্যকে নিজে থেকেই খুঁজে নেয়।', 'Filezy devices on the same Wi-Fi or cable find each other by themselves.')}</p>
    <input class="field big" bind:value={name} maxlength="40" aria-label={t('নাম', 'Name')} placeholder={t('যেমন: হিসাব বিভাগ', 'For example: Accounts')} onkeydown={(e) => e.key === 'Enter' && name.trim() && next()} />
  {:else if phone}
    <h1>{t('এই ফোন থেকে কী শেয়ার করবেন?', 'What will this phone share?')}</h1>
    <p class="dim">{t('না চাইলে খালি রাখুন। পরে যেকোনো সময় যোগ বা বাদ দেওয়া যাবে।', 'Leave it empty if you like. You can change it at any time.')}</p><Shares />
  {:else if step === 1}
    <h1>{t('এই পিসি কে দেখতে পারবে?', 'Who can see this PC?')}</h1>
    <Modes value={mode} choose={(k) => (mode = k)} />
    {#if mode === 'password'}<label class="q"><span>{t('পাসওয়ার্ড (কমপক্ষে ৪টি অক্ষর বা সংখ্যা)', 'Password (at least 4 characters)')}</span><input class="field big" bind:value={pw} autocomplete="off" /></label>{#if pw && pw.length < 4}<p class="bad small">{why('short')}</p>{/if}{/if}
    {#if mode === 'limited'}<Shares />{/if}
    <p class="small dim">{t('অন্যরা শুধু দেখতে ও কপি করতে পারবে, বদলাতে বা মুছতে পারবে না। এগুলো পরে “আমার শেয়ার” পাতায় বদলানো যায়।', 'Others can view and copy but not change or delete. You can change this later under “My shares”.')}</p>
  {:else}
    <h1>{t('কোন প্রিন্টার শেয়ার করবেন?', 'Which printers will you share?')}</h1><p class="dim">{t('চালু করলে নেটওয়ার্কের যে কেউ এই প্রিন্টারে প্রিন্ট দিতে পারবে, ফোন থেকেও।', 'Anyone on the network can print on it, from phones too.')}</p><Printers />
  {/if}
  <div class="row ft">{#if step}<button class="btn" onclick={() => step--}>{t('পেছনে', 'Back')}</button>{/if}<span class="grow"></span><button class="btn main" disabled={busy || !name.trim() || (mode === 'password' && step && pw.length < 4)} onclick={next}>{step === last ? t('শুরু করুন', 'Start') : t('পরের ধাপ', 'Next')}</button></div>
</div></div>
<style>
  .w { height: 100%; overflow: auto; display: grid; padding: 28px 18px; background: var(--bg) } .c { margin: auto; width: 100%; max-width: 760px; display: flex; flex-direction: column; gap: 18px } .lg { font-size: 20px } .ln { width: auto } .big { font-size: 18px; min-height: 50px } .ft { margin-top: 8px }
</style>
