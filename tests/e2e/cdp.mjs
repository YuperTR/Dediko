// Küçük bir Chromium DevTools istemcisi: her Page ayrı bir tarayıcı bağlamı (ayrı çerezler).
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
// Aynı anda birden fazla test çalışabilsin diye her birinin kendi portu ve profili olur.
const PORT = process.env.CDP_PORT ?? 9333;
export const sleep = ms => new Promise(r => setTimeout(r, ms));

export async function launch(out, { audio } = {}) {
  // `audio`: sahte mikrofonda bip yerine çalınacak dosya.
  const extra = audio ? [`--use-file-for-fake-audio-capture=${new URL(audio, import.meta.url).pathname}`] : [];
  const proc = spawn('chromium', ['--headless=new', '--disable-gpu', '--no-first-run', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--autoplay-policy=no-user-gesture-required', ...extra, `--user-data-dir=${out}/chr-${PORT}`,
    `--remote-debugging-port=${PORT}`, '--window-size=1280,800', 'about:blank'], { stdio: 'ignore' });
  let ver;
  for (let i = 0; i < 50 && !ver; i++) { await sleep(200); try { ver = await (await fetch(`http://127.0.0.1:${PORT}/json/version`)).json(); } catch {} }
  const browser = await Conn.open(ver.webSocketDebuggerUrl);
  return { proc, browser, out };
}

class Conn {
  static async open(url) { const c = new Conn(); c.ws = new WebSocket(url); c.id = 0; c.pending = new Map(); c.handlers = [];
    await new Promise(r => c.ws.onopen = r);
    c.ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id && c.pending.has(m.id)) { c.pending.get(m.id)(m); c.pending.delete(m.id); } else c.handlers.forEach(h => h(m)); };
    return c; }
  cmd(method, params = {}) { return new Promise(r => { const i = ++this.id; this.pending.set(i, r); this.ws.send(JSON.stringify({ id: i, method, params })); }); }
}

export async function newPage(env, name) {
  const ctx = (await env.browser.cmd('Target.createBrowserContext')).result.browserContextId;
  const tid = (await env.browser.cmd('Target.createTarget', { url: 'about:blank', browserContextId: ctx })).result.targetId;
  const c = await Conn.open(`ws://127.0.0.1:${PORT}/devtools/page/${tid}`);
  const p = new Page(c, env.out, name); await c.cmd('Page.enable'); await c.cmd('Runtime.enable');
  await c.cmd('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
  c.handlers.push(m => {
    if (m.method === 'Runtime.exceptionThrown') p.logs.push('EXC ' + m.params.exceptionDetails.text);
    if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') p.logs.push('err ' + m.params.args.map(a => a.value ?? a.description).join(' '));
  });
  return p;
}

class Page {
  constructor(c, out, name) { this.c = c; this.out = out; this.name = name; this.logs = []; }
  async js(expr) { const r = await this.c.cmd('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); return r.result?.result?.value; }
  // Test yalnız kendi arayüzünde gezer: yanlış derlenmiş bir davet bağlantısı onu demo veritabanına götürmesin.
  async goto(url) {
    const app = process.env.APP ?? 'http://localhost:8080';
    if (url.startsWith('http') && new URL(url).origin !== new URL(app).origin) throw new Error(`[${this.name}] test dışı adres: ${url} (beklenen ${app}; arayüzü DEDIKO_APP=${app} ile derle)`);
    await this.c.cmd('Page.navigate', { url });
  }
  async shot(file) { const r = await this.c.cmd('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${this.out}/${file}.png`, Buffer.from(r.result.data, 'base64')); }
  async waitFor(sel, ms = 15000) { for (let t = 0; t < ms; t += 150) { if (await this.js(`!!document.querySelector(${JSON.stringify(sel)})`)) return; await sleep(150); } throw new Error(`[${this.name}] bulunamadı: ${sel}`); }
  async waitText(txt, ms = 15000) { for (let t = 0; t < ms; t += 150) { if (await this.js(`document.body.textContent.includes(${JSON.stringify(txt)})`)) return; await sleep(150); } throw new Error(`[${this.name}] metin yok: ${txt}`); }
  async waitGone(txt, ms = 15000) { for (let t = 0; t < ms; t += 150) { if (!await this.js(`document.body.textContent.includes(${JSON.stringify(txt)})`)) return; await sleep(150); } throw new Error(`[${this.name}] metin hâlâ var: ${txt}`); }
  type(sel, val, n = 0) { return this.js(`(() => { const el = document.querySelectorAll(${JSON.stringify(sel)})[${n}]; if (!el) throw new Error('yok: ${sel}'); el.focus(); el.value = ${JSON.stringify(val)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`); }
  select(sel, val) { return this.js(`(() => { const el = document.querySelector(${JSON.stringify(sel)}); el.value = ${JSON.stringify(val)}; el.dispatchEvent(new Event('change', { bubbles: true })); })()`); }
  async click(txt, sel = 'button, a', ms = 10000) {
    const expr = `(() => { const els = [...document.querySelectorAll(${JSON.stringify(sel)})]; const el = els.find(e => e.innerText.trim() === ${JSON.stringify(txt)}) ?? els.find(e => e.innerText.trim().includes(${JSON.stringify(txt)})); if (!el || el.disabled) return false; el.click(); return true; })()`;
    for (let t = 0; t < ms; t += 150) { if (await this.js(expr)) return; await sleep(150); }
    throw new Error(`[${this.name}] tıklanamadı: ${txt}`);
  }
  async clickSel(sel, ms = 10000) {
    const expr = `(() => { const el = document.querySelector(${JSON.stringify(sel)}); if (!el) return false; el.click(); return true; })()`;
    for (let t = 0; t < ms; t += 150) { if (await this.js(expr)) return; await sleep(150); }
    throw new Error(`[${this.name}] tıklanamadı: ${sel}`);
  }
  // Gerçek kullanıcı tıklaması sayılır; ekran paylaşımı gibi izin isteyen işler bunu şart koşar.
  async tap(sel) { await this.waitFor(sel); await this.c.cmd('Runtime.evaluate', { expression: `document.querySelector(${JSON.stringify(sel)}).click()`, userGesture: true }); }
  // Sunucu adına tıklayınca açılan menüden bir işlem seçer.
  async serverMenu(item) { await this.clickSel('.server-menu-button'); await this.click(item, '.menu button'); }
  async setStatus(label) { await this.clickSel('.user-panel-main'); await this.click(label, '.user-panel .menu button'); }
  async key(key, code = key, vk = 0) { for (const type of ['keyDown', 'keyUp']) await this.c.cmd('Input.dispatchKeyEvent', { type, key, code, windowsVirtualKeyCode: vk }); }
  async until(expr, what, ms = 12000) { for (let t = 0; t < ms; t += 150) { if (await this.js(expr)) return; await sleep(150); } throw new Error(`[${this.name}] ${what}`); }
  url() { return this.js('location.pathname'); }
}

export async function step(name, fn, page) {
  try { await fn(); console.log('✓', name); }
  catch (e) { console.log('✗', name, '-', e.message); if (page) await page.shot('HATA-' + name.replace(/[^\w]+/g, '_').slice(0, 40)); throw e; }
}
