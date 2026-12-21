// API testleri için ortak yardımcılar: kullanıcı açma, istek, WebSocket olayları.
// `API=http://localhost:3001/api`: API testleri başka bir portta açılmış sunucuyla çalışır.
export const API = process.env.API ?? 'http://localhost:3000/api';
export const sleep = ms => new Promise(r => setTimeout(r, ms));
const n = Date.now().toString().slice(-6);
let fails = 0;
export const ok = (cond, name, extra = '') => { console.log(cond ? '✓' : '✗', name, cond ? '' : JSON.stringify(extra)); if (!cond) fails++; };
export function finish() { console.log(fails ? `\n${fails} test başarısız` : '\nHepsi geçti'); process.exit(fails ? 1 : 0); }
export async function ready() { for (let i = 0; i < 120; i++) { try { await fetch(API + '/health'); return; } catch { await sleep(1000); } } }

export async function user(name) {
  const r = await fetch(API + '/auth/register', { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ username: name + n, email: `${name}${n}@ornek.com`, password: 'gizli1234' }) });
  const cookie = r.headers.get('set-cookie').split(';')[0]; const me = await r.json();
  const raw = (method, path, body, headers = {}) => fetch(API + path, { method, headers: { cookie, ...headers }, body });
  const call = async (method, path, body) => {
    const res = await raw(method, path, body && JSON.stringify(body), { 'content-type': 'application/json' });
    const text = await res.text(); let b; try { b = JSON.parse(text); } catch { b = text || null; } return { status: res.status, body: b }; };
  const upload = async (file, type, data) => { const r = await raw('POST', `/attachments?name=${encodeURIComponent(file)}`, data, { 'content-type': type }); return { status: r.status, body: await r.json().catch(() => null) }; };
  return { me, id: me.id, name: me.username, cookie, call, raw, upload, events: [] };
}
export const connect = u => new Promise((resolve, reject) => {
  const ws = new WebSocket(API.replace('http', 'ws') + '/ws', { headers: { cookie: u.cookie } });
  ws.onmessage = e => { const ev = JSON.parse(e.data); u.events.push(ev); if (ev.type === 'ready') resolve(ws); };
  ws.onerror = reject; u.ws = ws;
});
export const got = (u, type, pred = () => true) => u.events.some(e => e.type === type && pred(e.data));
export async function waitEv(u, type, pred, ms = 3000) { for (let t = 0; t < ms; t += 50) { if (got(u, type, pred)) return true; await sleep(50); } return false; }

/** 1x1 PNG */
export const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
