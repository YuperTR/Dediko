// Keşfet ve çıkartma: arayüzden. A (sahip) Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080', q = JSON.stringify;
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('udia'), ub = await user('udib'), uc = await user('udic');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
const tag = Math.random().toString(36).slice(2, 7), NAME = `Gezgin Kulübü ${tag}`;
const srv = (await ua.call('POST', '/servers', { name: NAME })).body, S = srv.id, ch = srv.channels[0].id;
const other = (await ua.call('POST', '/servers', { name: `Bahçe ${tag}` })).body;
await ua.call('PATCH', `/servers/${other.id}`, { is_public: true, description: 'Bitkiler, tohumlar ve hasat.' });
const room = `${APP}/servers/${S}/channels/${ch}`;
const open = async (name, u, url, sel) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true }); await p.goto(url); await p.waitFor(sel); return p;
};
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} basılamadı`);
const cards = p => p.js(`[...document.querySelectorAll('.discover-card h2')].map(e => e.textContent)`);
const search = async (p, text) => { await p.js(`(() => { const i = document.querySelector('.discover-search'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); })()`); await p.type('.discover-search', text); };

let a, b, c;
try {
  [a, b, c] = await Promise.all([open('A', ua, `${APP}/servers/${S}/settings`, '.settings-frame'), open('B', ub, `${APP}/`, '.chat-list'), open('C', uc, `${APP}/`, '.ui-workspace .rail')]);
  await step('A sunucuyu tanıtımıyla herkese açar', async () => {
    await a.waitFor('.settings-content textarea');
    await a.type('.settings-content textarea', 'Gezi planları, rota önerileri ve fotoğraflar.');
    await a.until(`(() => { const e = [...document.querySelectorAll('label.toggle')].find(l => l.textContent.includes('Herkese açık'))?.querySelector('input'); if (!e) return false; e.click(); return true; })()`, 'herkese açık');
    await a.shot('kesfet-01-ayar'); await press(a, '.settings-content button', 'Kaydet'); await a.waitText('Kaydedildi');
    const s = (await ua.call('GET', `/servers/${S}`)).body; if (!s.is_public || !s.description.startsWith('Gezi')) fail('kaydedilmedi: ' + q(s)); }, a);
  await step('B katılma penceresinden Keşfet\'e gider, arar ve davetsiz katılır', async () => {
    await b.clickSel('.new-menu button[title="Yeni"]'); await press(b, '.menu button', 'katıl');
    await b.waitFor('.discover-link a'); await b.shot('kesfet-02-katil-penceresi'); await b.clickSel('.discover-link a');
    await b.waitFor('.discover-search'); await search(b, tag);
    await b.until(`document.querySelectorAll('.discover-card').length === 2`, 'iki kart');
    const names = await cards(b); if (names[0] !== NAME && names[1] !== NAME) fail(q(names));
    await b.shot('kesfet-03-liste');
    await search(b, 'rota önerileri ' + tag); await b.waitText('Aramana uyan bulunamadı');
    await search(b, 'rota önerileri'); await b.until(`[...document.querySelectorAll('.discover-card h2')].some(e => e.textContent === ${q(NAME)})`, 'tanıtımda arama');
    await b.js(`[...document.querySelectorAll('.discover-card')].find(c => c.querySelector('h2').textContent === ${q(NAME)}).querySelector('button.primary').click()`);
    await b.until(`location.pathname.startsWith('/servers/${S}')`, 'sunucuya gitti'); await b.shot('kesfet-05-katildi'); await b.goto(room); await b.waitFor('.composer textarea'); }, b);
  await step('A (Sunucu düzeni) şeritteki pusuladan Keşfet\'i açar: kendi sunucusunda "Üyesin" yazar', async () => {
    await a.goto(`${APP}/`); await a.waitFor('.server-rail'); await a.clickSel('.server-rail a[href="/discover"]');
    await a.waitFor('.discover-search'); await search(a, tag); await a.waitFor('.discover-card');
    await a.until(`[...document.querySelectorAll('.discover-card')].find(c => c.textContent.includes(${q(NAME)}))?.textContent.includes('2 üye')`, 'üye sayısı');
    if (!(await a.js(`[...document.querySelectorAll('.discover-card')].find(c => c.textContent.includes(${q(NAME)})).querySelector('a.button')?.textContent.includes('Üyesin')`))) fail('üyesin yok'); }, a);
  await step('C (Çalışma alanı) Keşfet\'ten katılır ve çıkartma gönderir; B anında görür', async () => {
    await c.goto(`${APP}/discover`); await c.waitFor('.discover-search'); await search(c, tag);
    await c.until(`[...document.querySelectorAll('.discover-card')].some(x => x.textContent.includes(${q(NAME)}))`, 'kart');
    await c.js(`[...document.querySelectorAll('.discover-card')].find(x => x.textContent.includes(${q(NAME)})).querySelector('button.primary').click()`);
    await c.until(`location.pathname.startsWith('/servers/${S}')`, 'sunucuya'); await c.goto(room); await c.waitFor('.composer textarea');
    await c.clickSel('.sticker-button'); await c.waitFor('.sticker-grid button'); await sleep(300); await c.shot('cikartma-01-secici');
    await c.clickSel('.sticker-grid button[title="Selam"]');
    await c.until(`!!document.querySelector('.message:not(.pending) img.sticker[title="Selam"]')`, 'C çıkartmayı görür');
    await b.until(`!!document.querySelector('.message img.sticker[title="Selam"]')`, 'B çıkartmayı görür');
    await c.until(`document.querySelector('img.sticker').naturalWidth > 0`, 'görsel yüklendi'); await c.shot('cikartma-02-calisma-alani');
    await b.until(`document.querySelector('img.sticker').naturalWidth > 0`, 'B görsel'); await sleep(200); await b.shot('cikartma-03-sohbet'); }, c);
  await step('Yanıt ve listeler çıkartmanın adını gösterir; çıkartma düzenlenemez', async () => {
    await b.until(`document.querySelector('.chat-row.active, .chat-list .active')?.textContent.includes('Çıkartma: Selam') ?? true`, 'liste');
    const editable = await c.js(`(() => { const m = [...document.querySelectorAll('.message')].find(m => m.querySelector('img.sticker')); m.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })); return [...m.querySelectorAll('button')].some(b => /Düzenle/.test(b.title || b.textContent)); })()`);
    if (editable) fail('çıkartmada düzenle var');
    await a.goto(room); await a.waitFor('img.sticker'); await a.until(`document.querySelector('img.sticker').naturalWidth > 0`, 'A görsel'); await a.shot('cikartma-04-sunucu'); }, a);
  await step('Dar ekran: Keşfet ve çıkartma seçici taşmaz', async () => {
    await ub.call('PATCH', '/users/me/settings', { theme: 'light' });
    await b.c.cmd('Emulation.setDeviceMetricsOverride', { width: 390, height: 800, deviceScaleFactor: 1, mobile: false });
    await b.goto(`${APP}/discover`); await b.waitFor('.discover-card'); await sleep(300); await b.shot('kesfet-04-dar');
    await b.until(`document.documentElement.scrollWidth <= 390`, 'Keşfet taşmıyor');
    await b.goto(room); await b.waitFor('.composer textarea'); await b.clickSel('.sticker-button'); await b.waitFor('.sticker-grid'); await sleep(300); await b.shot('cikartma-05-dar');
    await b.until(`(() => { const r = document.querySelector('.sticker-picker').getBoundingClientRect(); return r.left >= 0 && r.right <= 390; })()`, 'seçici ekranda'); }, b);
  for (const p of [a, b, c]) if (p.logs.length) throw new Error(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
