// Dediko arayüz testi: Chromium'u DevTools protokolüyle yönetir.
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
const OUT = process.argv[2];
const PORT = process.env.CDP_PORT ?? 9333;
const chrome = spawn('chromium', ['--headless=new', '--disable-gpu', '--no-first-run', `--user-data-dir=${OUT}/chr-${PORT}`,
  `--remote-debugging-port=${PORT}`, '--window-size=1100,850', 'about:blank'], { stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
let ws, id = 0; const pending = new Map(); const logs = [];
try {
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try { target = (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find(t => t.type === 'page'); } catch {}
  }
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise(r => ws.onopen = r);
  ws.onmessage = e => { const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
    if (m.method === 'Runtime.exceptionThrown') logs.push('EXC ' + m.params.exceptionDetails.text);
    if (m.method === 'Runtime.consoleAPICalled' && ['error','warning'].includes(m.params.type)) logs.push(m.params.type + ' ' + m.params.args.map(a => a.value ?? a.description).join(' '));
  };
  const cmd = (method, params = {}) => new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  const js = async expr => (await cmd('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true })).result?.result?.value;
  const shot = async name => { const r = await cmd('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${OUT}/${name}.png`, Buffer.from(r.result.data, 'base64')); console.log('foto:', name); };
  const waitFor = async (sel, ms = 15000) => { for (let t = 0; t < ms; t += 150) { if (await js(`!!document.querySelector(${JSON.stringify(sel)})`)) return true; await sleep(150); } throw new Error('bulunamadı: ' + sel); };
  const waitText = async (txt, ms = 15000) => { for (let t = 0; t < ms; t += 150) { if (await js(`document.body.innerText.includes(${JSON.stringify(txt)})`)) return true; await sleep(150); } throw new Error('metin yok: ' + txt); };
  const type = (sel, val) => js(`(() => { const el = document.querySelectorAll(${JSON.stringify(sel)})[0]; el.focus(); el.value = ${JSON.stringify(val)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  const typeNth = (sel, n, val) => js(`(() => { const el = document.querySelectorAll(${JSON.stringify(sel)})[${n}]; el.focus(); el.value = ${JSON.stringify(val)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  const clickText = (txt, sel = 'button, a') => js(`(() => { const el = [...document.querySelectorAll(${JSON.stringify(sel)})].find(e => e.innerText.trim().includes(${JSON.stringify(txt)})); if (!el) return false; el.click(); return true; })()`);
  const step = async (name, fn) => { try { await fn(); console.log('✓', name); } catch (e) { console.log('✗', name, '-', e.message); await shot('HATA-' + name.replace(/\W+/g, '_')); throw e; } };

  await cmd('Page.enable'); await cmd('Runtime.enable');
  const user = 'e2e' + Date.now().toString().slice(-6);

  await step('kayıt sayfası açılıyor', async () => { await cmd('Page.navigate', { url: (process.env.APP ?? 'http://localhost:8080') + '/register' }); await waitText('Hesap oluştur'); });
  await step('anlık uyarı: geçersiz kullanıcı adı', async () => { await typeNth('input', 0, 'a b'); await waitText('sadece harf'); await typeNth('input', 0, 'ab'); await waitText('en az 3'); });
  await step('şifre uyuşmazlığı uyarısı', async () => { await typeNth('input', 0, user); await typeNth('input', 2, 'gizli1234'); await typeNth('input', 3, 'gizli12'); await waitText('Şifreler eşleşmiyor'); await shot('01-kayit'); });
  await step('kayıt ol → ana ekran', async () => {
    await typeNth('input', 1, `${user}@ornek.com`); await typeNth('input', 3, 'gizli1234');
    await clickText('Kayıt ol', 'button'); await waitText('Merhaba,'); await shot('02-ana-ekran'); });
  await step('durum: rahatsız etmeyin + özel durum', async () => {
    await js(`document.querySelector('.user-panel-main').click()`); await waitFor('.status-picker'); await clickText('Rahatsız etmeyin'); await waitFor('.user-panel-main .presence-dnd'); await js(`document.querySelector('.user-panel-main').click()`); await waitFor('.status-picker');
    await type('input[placeholder^="Özel durum"]', 'Ödev yapıyorum'); await clickText('Ayarla', 'button'); await waitText('Ödev yapıyorum'); await shot('03-durum'); });
  await step('ayarlar > profil: görünen ad', async () => {
    await js(`document.querySelector('a[title="Ayarlar"]').click()`); await waitText('Profil fotoğrafı');
    await type('input[maxlength="32"]', 'Test Öğrenci'); await clickText('Kaydet'); await waitText('Kaydedildi'); await shot('04-ayarlar-profil'); });
  await step('görünüm: sohbet düzeni + açık tema', async () => {
    await clickText('Görünüm'); await waitText('Arayüz düzeni');
    await clickText('Sohbet düzeni'); await sleep(500); await clickText('Açık'); await sleep(600);
    const cls = await js(`document.querySelector('.root').className`); if (!cls.includes('layout-chat') || !cls.includes('theme-light')) throw new Error(cls);
    await shot('05-gorunum'); });
  await step('gizlilik: varsayılan kapalı, açılabiliyor', async () => {
    await clickText('Gizlilik'); await waitText('Okundu bilgisi');
    const before = await js(`[...document.querySelectorAll('input[type=checkbox]')].map(c => c.checked).join()`); if (before !== 'false,false') throw new Error('varsayılan: ' + before);
    await js(`document.querySelectorAll('input[type=checkbox]')[0].click()`); await sleep(600);
    const after = await js(`[...document.querySelectorAll('input[type=checkbox]')].map(c => c.checked).join()`); if (after !== 'true,false') throw new Error('sonra: ' + after);
    await shot('06-gizlilik'); });
  await step('sayfa yenilenince oturum ve ayarlar korunuyor', async () => {
    await cmd('Page.reload'); await waitText('Profil fotoğrafı'); await sleep(500);
    const cls = await js(`document.querySelector('.root').className`); if (!cls.includes('layout-chat') || !cls.includes('theme-light')) throw new Error(cls); });
  await step('çıkış → giriş ekranı', async () => { await clickText('Hesap'); await clickText('Çıkış yap'); await waitText('Tekrar hoş geldin'); });
  await step('yanlış şifre hatası', async () => { await typeNth('input', 0, user); await typeNth('input', 1, 'yanlis999'); await clickText('Giriş yap', 'button'); await waitText('hatalı'); await shot('07-yanlis-sifre'); });
  await step('doğru şifreyle giriş', async () => { await typeNth('input', 1, 'gizli1234'); await clickText('Giriş yap', 'button'); await waitText('Test Öğrenci'); });
} finally {
  if (logs.length) console.log('konsol:', logs.slice(0, 10));
  ws?.close(); chrome.kill();
}