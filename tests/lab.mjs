// A small network of Filezy devices on this machine, for trying out the interface.
import { spawn } from 'node:child_process'
import { mkdirSync, writeFileSync, mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createRequire } from 'node:module'
let P
export const pw = new Proxy({}, { get: (_, k) => (P ??= createRequire(import.meta.url)('playwright'))[k] })

export async function device(name, { drives = '', pick = {}, env = {} } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'fz-'))
  mkdirSync(join(dir, 'home/Downloads'), { recursive: true })
  const p = spawn(fileURLToPath(new URL('../target/debug/filezy-headless' + (process.platform === 'win32' ? '.exe' : ''), import.meta.url)), ['--dir', join(dir, 'data'), '--port', '0', '--web', '0', '--quiet', '--name', name],
    { env: { ...process.env, HOME: join(dir, 'home'), USERPROFILE: join(dir, 'home'), FILEZY_DRIVES: drives, FILEZY_PICK_FILES: pick.files || '', FILEZY_PICK_FOLDER: pick.folder || '', ...env }, stdio: ['ignore', 'pipe', 'inherit'] })
  const line = await new Promise((ok) => p.stdout.once('data', (d) => ok(JSON.parse(String(d).split('\n')[0]))))
  const o = new URL(line.owner)
  const cookie = (await fetch(line.owner, { redirect: 'manual' })).headers.get('set-cookie').split(';')[0]
  const d = { ...line, name, dir, home: join(dir, 'home'), web: `http://127.0.0.1:${line.web}`, stop: () => p.kill() }
  d.call = async (path, body, method) => { const r = await fetch(o.origin + path, { method: method || (body === undefined ? 'GET' : 'POST'), headers: { cookie, 'x-fz': '1', 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) }); return r.json() }
  d.get = async (path) => { const r = await fetch(o.origin + path, { headers: { cookie } }); return [r.status, Buffer.from(await r.arrayBuffer())] }
  d.know = (x) => d.call('/local/add', { addr: `127.0.0.1:${x.port}` })
  return d
}
export function files(dir, map) { for (const [k, v] of Object.entries(map)) { const p = join(dir, k); mkdirSync(join(p, '..'), { recursive: true }); writeFileSync(p, v) } return dir }
