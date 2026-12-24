// Yönetici paneli: arayüzden. Yönetici (ADMIN_USERS=yonetici) ayarlardaki bağlantıdan girer; istatistik, askıya alma, sunucu silme.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { API, user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080', q = JSON.stringify;
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const creds = { username: 'yonetici', email: 'yonetici@ornek.com', password: 'gizli1234' };
let r = await fetch(API + '/auth/register', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(creds) });
if (r.status === 409) r = await fetch(API + '/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ login: 'yonetici', password: 'gizli1234' }) });
const bossCookie = r.headers.get('set-cookie').split(';')[0];
await fetch(API + '/users/me/settings', { method: 'PATCH', headers: { cookie: bossCookie, 'content-type': 'application/json' }, body: JSON.stringify({ layout: 'server', theme: 'dark' }) });
const ua = await user('uadma'), ub = await user('uadmb');
await ua.call('PATCH', '/users/me', { display_name: 'Arda' }); await ua.call('PATCH', '/users/me/settings', { layout: 'chat' });
const tag = Math.random().toString(36).slice(2, 7);
const srv = (await ua.call('POST', '/servers', { name: `Kapanacak ${tag}` })).body;
await ua.call('POST', `/channels/${srv.channels[0].id}/messages`, { content: 'son mesaj' });
const open = async (name, cookie, url, sel) => {
  const p = await newPage(env, name); const [k, v] = cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true }); await p.goto(url); await p.waitFor(sel); return p;
};
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} basılamadı`);
const search = async (p, text) => { await p.js(`(() => { const i = document.querySelector('.admin-toolbar input'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); })()`); await p.type('.admin-toolbar input', text); };

let y, a;
try {
  [y, a] = await Promise.all([open('Y', bossCookie, `${APP}/settings`, '.settings-frame'), open('A', ua.cookie, `${APP}/servers/${srv.id}/channels/${srv.channels[0].id}`, '.composer textarea')]);
  await step('Sıradan kullanıcı paneli görmez', async () => {
    const p = await open('B', ub.cookie, `${APP}/settings`, '.settings-frame');
    await press(p, '.settings-nav button', 'Hesap'); await sleep(300); if (await p.js(`!!document.querySelector('.admin-link')`)) fail('bağlantı var');
    await p.goto(`${APP}/admin`); await p.waitText('Sayfa bulunamadı'); await p.c.close?.(); }, y);
  await step('Yönetici ayarlardaki bağlantıdan panele girer: istatistikler ve grafik', async () => {
    await press(y, '.settings-nav button', 'Hesap'); await y.waitFor('.admin-link'); await y.shot('yonetici-00-ayarlar'); await y.clickSel('.admin-link'); await y.waitFor('.admin-tiles li'); await y.waitFor('.admin-bar');
    if (await y.js(`document.querySelectorAll('.admin-bar').length`) !== 14) fail('14 gün yok');
    const tiles = await y.js(`[...document.querySelectorAll('.admin-tiles li')].map(l => l.textContent).join('|')`);
    if (!/Kullanıcı\d+/.test(tiles) || !tiles.includes('Mesaj')) fail(tiles);
    await sleep(200); await y.shot('yonetici-01-istatistik'); }, y);
  await step('Kullanıcıyı arar ve askıya alır; açık oturumu kapanır', async () => {
    await press(y, '.admin-tabs button', 'Kullanıcılar'); await y.waitFor('.admin-toolbar input'); await search(y, ua.name);
    await y.until(`document.querySelectorAll('.admin-table tbody tr').length === 1 && document.querySelector('.admin-table tbody tr').textContent.includes('Arda')`, 'arama');
    await press(y, '.admin-table button', 'Askıya al'); await y.waitFor('.modal'); await y.shot('yonetici-02-onay');
    await press(y, '.modal button.danger', 'Askıya al'); await y.waitFor('.admin-table tr.suspended'); await y.shot('yonetici-03-askida');
    await a.until(`location.pathname === '/login' || document.body.textContent.includes('Giriş yap')`, 'A çıkışa düştü', 15000);
    await press(y, '.admin-table button', 'Askıyı kaldır'); await y.until(`!document.querySelector('.admin-table tr.suspended')`, 'askı kalktı');
    await search(y, 'yonetici'); await y.until(`document.querySelector('.admin-table tbody tr')?.textContent.includes('Yönetici')`, 'yönetici etiketi');
    if (await y.js(`!!document.querySelector('.admin-table tbody tr button')`)) fail('yöneticide askı düğmesi var'); }, y);
  await step('Sunucuyu onayla siler', async () => {
    await press(y, '.admin-tabs button', 'Sunucular'); await search(y, tag);
    await y.until(`document.querySelector('.admin-table tbody tr')?.textContent.includes('Kapanacak')`, 'sunucu');
    await press(y, '.admin-table button', 'Sil'); await y.waitText('Geri alınamaz'); await y.shot('yonetici-04-sunucu-sil');
    await press(y, '.modal button.danger', 'Kalıcı olarak sil'); await y.waitText('Sunucu bulunamadı');
    if ((await ua.call('GET', `/servers/${srv.id}`)).status !== 401 && (await fetch(API + `/servers/${srv.id}`, { headers: { cookie: bossCookie } })).status !== 404) fail('silinmedi'); }, y);
  await step('Dar ekran ve açık tema', async () => {
    await fetch(API + '/users/me/settings', { method: 'PATCH', headers: { cookie: bossCookie, 'content-type': 'application/json' }, body: JSON.stringify({ theme: 'light' }) });
    await y.c.cmd('Emulation.setDeviceMetricsOverride', { width: 390, height: 820, deviceScaleFactor: 1, mobile: false });
    await y.goto(`${APP}/admin`); await y.waitFor('.admin-bar'); await sleep(300); await y.shot('yonetici-05-dar');
    await y.until(`document.documentElement.scrollWidth <= 390`, 'taşma yok');
    await press(y, '.admin-tabs button', 'Kullanıcılar'); await y.waitFor('.admin-table'); await sleep(200); await y.shot('yonetici-06-dar-kullanicilar');
    await y.until(`document.documentElement.scrollWidth <= 390`, 'tablo taşmıyor'); }, y);
  if (y.logs.length) throw new Error('[Y] konsol: ' + y.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [y, a]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
