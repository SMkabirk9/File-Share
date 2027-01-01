import { device } from './lab.mjs'
import { execFileSync } from 'node:child_process'
import { existsSync, rmSync, statSync, writeFileSync, readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
const nap = (t) => new Promise((r) => setTimeout(r, t))
// Sample files: three pages with one sideways, a photo with transparency, and Bangla text.
writeFileSync('C:/fz/make.py', `
from PIL import Image, ImageDraw
import pypdfium2 as p
ims=[]
for i,s in enumerate([(1240,1754),(1754,1240),(1240,1754)]):
    m=Image.new('RGB',s,'white'); d=ImageDraw.Draw(m); d.rectangle((60,60,s[0]-60,s[1]-60),outline=(11,92,75),width=20); d.text((200,200),f'Page {i+1}',fill='black',font_size=160); ims.append(m)
ims[0].save('C:/fz/doc.pdf',save_all=True,append_images=ims[1:],resolution=150)
m=Image.new('RGBA',(1600,900),(0,0,0,0)); ImageDraw.Draw(m).ellipse((200,100,1400,800),fill=(200,60,40,255)); m.save('C:/fz/photo.png')
`)
writeFileSync('C:/fz/look.py', `
import sys, pypdfium2 as p
d=p.PdfDocument('C:/fz/out.pdf'); n=len(d); dark=[]
for i in range(n):
    m=d[i].render(scale=1).to_pil().convert('L'); m.save(f'out/{sys.argv[1]}-{i+1}.png'); h=m.histogram(); dark.append(round(sum(h[:200])/sum(h),4))
import json; print(json.dumps({'n':n,'dark':dark,'size':[d[i].get_size() for i in range(n)]}))
`)
execFileSync('python', ['C:/fz/make.py'], { stdio: 'inherit' })
writeFileSync('C:/fz/note.txt', 'বাংলা লেখা: মোট ১২,৫০০ টাকা\r\n' + Array.from({ length: 120 }, (_, i) => `Line ${i + 1} হিসাব`).join('\r\n'))
const B = await device('Printer PC'), A = await device('Other PC')
await A.know(B); for (const d of [A, B]) await d.call('/local/settings', { mode: 'limited' })
const list = await B.call('/local/printers'); console.log(list)
assert(list.some((p) => p.name === 'Filezy Test'))
await B.call('/local/settings', { printers: ['Filezy Test'] })
async function print(name, opts = {}) {
  rmSync('C:/fz/out.pdf', { force: true })
  const { id, error } = await A.call('/x/print', { local: 'C:/fz/' + name, name, to: B.id, opts: { printer: 'Filezy Test', ...opts } })
  assert(id, error)
  let j; for (let i = 0; i < 300; i++) { j = await A.call(`/x/p/${B.id}/print/${id}`); if (['done', 'error'].includes(j.state)) break; await nap(100) }
  if (j.state === 'error') return j.error
  assert.equal(j.state, 'done')
  let was = -1; for (let i = 0; i < 100; i++) { await nap(300); const s = existsSync('C:/fz/out.pdf') ? statSync('C:/fz/out.pdf').size : 0; if (s && s === was) break; was = s }
  const r = JSON.parse(execFileSync('python', ['C:/fz/look.py', name.replace('.', '_') + '_' + Object.values(opts).join('')])); console.log(name, opts, r); return r
}
let bad = 0
try {
  let r = await print('doc.pdf'); assert.equal(r.n, 3); assert(r.dark.every((d) => d > 0.02))
  r = await print('doc.pdf', { pages: '2-3', paper: 'A4' }); assert.equal(r.n, 2)
  r = await print('photo.png'); assert.equal(r.n, 1); assert(r.size[0][0] > r.size[0][1], 'a wide photo is printed sideways'); assert(r.dark[0] > 0.2 && r.dark[0] < 0.8)
  r = await print('note.txt'); assert(r.n >= 2 && r.n <= 5); assert(r.dark[0] > 0.01)
  writeFileSync('C:/fz/a.docx', 'x'); assert.match(await print('a.docx'), /no_office|convert_failed/)
  writeFileSync('C:/fz/bad.pdf', 'x'); assert.equal(await print('bad.pdf'), 'bad_file')
  assert.equal(await print('doc.pdf', { pages: '9' }), 'no_pages')
  console.log('WINDOWS PRINT OK')
} catch (e) { bad = 1; console.error(e) }
A.stop(); B.stop(); process.exit(bad)
