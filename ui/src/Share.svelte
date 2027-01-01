<script>
  import { s, t, set } from './store.svelte.js'
  import Modes from './Modes.svelte'
  import Shares from './Shares.svelte'
  import Printers from './Printers.svelte'
  import Switch from './Switch.svelte'
  let { modes } = $props()
  const st = $derived(s.st)
  function mode(k) { if (k === 'password') s.dlg = { k: 'newpw', mode: true }; else if (k === 'open' && st.mode !== 'open') s.dlg = { k: 'openall' }; else set({ mode: k }) }
</script>
<div class="page"><div class="in">
  <h1>{t('আমার শেয়ার', 'My shares')}</h1>
  <div class="set"><Switch label={t('ফাইল শেয়ারিং', 'File sharing')} note={st.sharing ? t('চালু। বন্ধ করলে নিচের তালিকা অক্ষত থাকবে, শুধু অন্যরা কিছু দেখতে পাবে না।', 'On. Turning it off keeps the list below but hides everything from others.') : t('বন্ধ। অন্যরা এখন কোনো ফাইল দেখতে পাচ্ছে না। আপনি অন্যদের ফাইল আগের মতোই নিতে পারবেন।', 'Off. Others see no files now. You can still take files from them.')} on={st.sharing} change={(v) => set({ sharing: v })} /></div>
  {#if !st.phone}
    <section class="sect"><h2>{t('এই পিসি কে দেখতে পারবে?', 'Who can see this PC?')}</h2>
      <Modes value={st.mode} choose={mode} />
      {#if st.mode === 'password'}<div class="row wrap"><button class="btn" onclick={() => (s.dlg = { k: 'newpw' })}>{t('পাসওয়ার্ড বদলান', 'Change password')}</button><span class="small dim">{t('বদলালে আগে যারা ঢুকেছিল, সবাইকে নতুন পাসওয়ার্ড দিতে হবে।', 'After a change everyone has to enter the new one.')}</span></div>{/if}
    </section>
  {/if}
  <section class="sect"><h2>{st.phone ? t('এই ফোন থেকে যা শেয়ার করছেন', 'What this phone shares') : st.mode === 'limited' ? t('শেয়ার করা ফোল্ডার ও ড্রাইভ', 'Shared folders and drives') : t('দ্রুত খোলার জন্য আলাদা ফোল্ডার', 'Folders to show first')}</h2>
    {#if st.phone}<p class="dim">{t('শুধু এই তালিকার জিনিসগুলোই অন্যরা দেখতে পায়। ফোনের আর কিছু দেখা যায় না।', 'Others see only what is on this list. Nothing else on the phone is visible.')}</p>{/if}
    <Shares />
  </section>
  {#if !st.phone}
    <section class="sect"><h2>{t('প্রিন্টার', 'Printers')}</h2><p class="dim">{t('চালু করা প্রিন্টারে নেটওয়ার্কের যে কেউ প্রিন্ট দিতে পারবে। তাদের কোনো ড্রাইভার লাগবে না।', 'Anyone on the network can print on the ones you turn on. They need no driver.')}</p><Printers /></section>
    <section class="sect"><h2>{t('অন্যরা কী করতে পারবে', 'What others may do')}</h2><div class="set">
      <Switch label={t('ফাইল বদলানো ও মোছার অনুমতি', 'Allow changing and deleting')} note={t('বন্ধ থাকলে অন্যরা শুধু দেখতে ও কপি করতে পারে। মোছা ফাইল রিসাইকেল বিনে যায়।', 'When off, others can only view and copy. Deleted files go to the recycle bin.')} on={st.allow_write} change={(v) => set({ allow_write: v })} />
      <Switch label={t('লুকানো ও সিস্টেম ফাইল দেখানো', 'Show hidden and system files')} note={t('ব্রাউজারে সেভ করা পাসওয়ার্ডের মতো গোপন জিনিসও এতে দেখা যেতে পারে। দরকার না হলে বন্ধ রাখুন।', 'This can expose private data such as saved browser passwords. Keep it off unless needed.')} on={st.show_hidden} change={(v) => set({ show_hidden: v })} />
    </div></section>
  {/if}
</div></div>
