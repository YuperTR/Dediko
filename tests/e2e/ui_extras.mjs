// Arama, sabitleme, kayıtlılar, iletme, anket, grup ve dosyalar: arayüzden. A Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { PNG, user } from './api.mjs';
const OUT = process.argv[2], APP = 'http://localhost:8080';
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('exta'), ub = await user('extb'), uc = await user('extc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
for (const [x, y] of [[ua, ub], [ua, uc], [ub, uc]]) { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); }
const srv = (await ua.call('POST', '/servers', { name: 'Rust Kulübü' })).body, S = srv.id;
const { code } = (await ua.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const ch = srv.channels[0].id, room = `${APP}/servers/${S}/channels/${ch}`;
const post = (u, content, extra = {}) => u.call('POST', `/channels/${ch}/messages`, { content, ...extra });
await post(ua, 'İlk toplantı Salı günü saat 14:00’te, kütüphanenin ikinci katındaki büyük çalışma odasında');
for (let i = 1; i <= 120; i++) await post(i % 3 ? ub : uc, `sohbet mesajı ${i}`);
const open = async (name, u, url, sel) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: 'http://localhost:3000', httpOnly: true });
  await p.goto(url); await p.waitFor(sel); return p;
};
const q = s => JSON.stringify(s);
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} (${sel})`);
const tick = (p, sel, label) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(label)}))?.querySelector('input'); if (!e || e.disabled) return false; e.click(); return true; })()`, label);
const action = async (p, text, item) => {
  await p.until(`(() => { const m = [...document.querySelectorAll('.message')].find(m => m.textContent.includes(${q(text)})); const b = m?.querySelector('[title="Diğer işlemler"]'); if (!b) return false; b.click(); return true; })()`, 'mesaj menüsü: ' + text);
  await press(p, '.point-menu button', item); };
const inView = (p, text) => p.until(`(() => { const r = [...document.querySelectorAll('.message')].find(m => m.textContent.includes(${q(text)}))?.getBoundingClientRect(); return r && r.top > 0 && r.bottom < innerHeight; })()`, 'görünür: ' + text);
const say = async (p, text) => { await p.type('.composer textarea', text); await p.key('Enter', 'Enter', 13); };
const results = (p, n) => p.until(`document.querySelectorAll('.side-drawer .result').length === ${n}`, `${n} sonuç`);

let a, b, c;
try {
  [a, b, c] = [await open('A', ua, room, '.message'), await open('B', ub, room, '.message'), await open('C', uc, room, '.message')];
  await step('Arama, yüklü olmayan eski mesajı bulur ve açar', async () => {
    await a.clickSel('.header-tools [title="Mesajlarda ara"]'); await a.type('.drawer-search input', 'TOPLANTI sal'); await results(a, 1);
    if (await a.js(`(() => { const d = document.querySelector('.drawer-body'); return d.scrollWidth > d.clientWidth; })()`)) fail('uzun sonuç panelden taşıyor');
    await a.shot('extra-01-arama'); await a.clickSel('.side-drawer .result'); await inView(a, 'İlk toplantı'); await a.waitText('Daha yeni mesajları yükle');
    await a.shot('extra-02-eski-mesaj'); }, a);
  await step('Eskiye bakarken yeni mesaj araya girmez; sonraki sayfa sırayla gelir', async () => {
    await post(ub, 'bu arada yeni mesaj'); await sleep(500);
    if (await a.js(`[...document.querySelectorAll('.message')].some(m => m.textContent.includes('bu arada yeni'))`)) fail('yeni mesaj araya girdi');
    const before = await a.js(`document.querySelectorAll('.message').length`);
    await press(a, 'button', 'Daha yeni mesajları yükle'); await a.until(`document.querySelectorAll('.message').length === ${before + 50}`, '50 mesaj daha');
    await press(a, '.jump-latest', 'mesaj'); await inView(a, 'bu arada yeni mesaj'); }, a);
  await step('Süzgeçler: kişi ve yer', async () => {
    await a.type('.drawer-search input', 'sohbet mesajı 11'); await a.until(`document.querySelectorAll('.side-drawer .result').length > 1`, 'çok sonuç');
    await press(a, '.drawer-search button', 'Süzgeçler');
    await a.until(`(() => { const s = document.querySelector('.search-filters select'); const o = [...s.options].find(o => o.textContent === 'Bora'); if (!o) return false; s.value = o.value; s.dispatchEvent(new Event('change', { bubbles: true })); return true; })()`, 'Bora seçeneği');
    await a.until(`(() => { const r = [...document.querySelectorAll('.side-drawer .result strong')]; return r.length && r.every(e => e.textContent === 'Bora'); })()`, 'sadece Bora'); await a.shot('extra-03-suzgec');
    await a.clickSel('[title="Paneli kapat"]'); }, a);
  await step('A sabitler, B ve C sabitlenenlerde görür; izinsizde düğme yok', async () => {
    await say(a, 'Ders notları burada'); await action(a, 'Ders notları', 'Sabitle'); await b.waitText('Sabitlendi');
    for (const [p, n] of [[b, 'sohbet'], [c, 'calisma']]) { await p.clickSel('.header-tools [title="Sabitlenen mesajlar"]'); await results(p, 1); await p.shot(`extra-04-sabit-${n}`); }
    await b.until(`(() => { const m = [...document.querySelectorAll('.message')].find(m => m.textContent.includes('Ders notları')); m.querySelector('[title="Diğer işlemler"]').click(); return true; })()`, 'menü');
    await b.waitFor('.point-menu'); if (await b.js(`document.querySelector('.point-menu').textContent.includes('abitle')`)) fail('B sabitleyebiliyor');
    await press(b, '.point-menu button', 'Kaydet'); await b.waitText('Kayıtlı'); await press(b, '.side-drawer [role=tab]', 'Kayıtlı'); await results(b, 1);
    await action(a, 'Ders notları', 'Sabitlemeyi kaldır'); await results(c, 0); }, b);
  await step('Kayıtlılardan çıkarma', async () => {
    await action(b, 'Ders notları', 'Kayıtlardan çıkar'); await results(b, 0); await b.clickSel('[title="Paneli kapat"]'); await c.clickSel('[title="Paneli kapat"]'); }, b);
  await step('C anket açar, A ve B oy verir', async () => {
    await c.clickSel('.composer [title="Anket oluştur"]'); await c.waitFor('.modal'); await c.type('.modal input', 'Sunum hangi gün?');
    await c.type('.poll-options input', 'Pazartesi', 0); await c.type('.poll-options input', 'Cuma', 1); await press(c, '.modal button', 'Seçenek ekle'); await c.type('.poll-options input', 'Fark etmez', 2);
    await c.shot('extra-05-anket-penceresi'); await press(c, '.modal button.primary', 'Gönder');
    await press(a, '.poll-option', 'Cuma'); await press(b, '.poll-option', 'Cuma'); await c.until(`document.querySelectorAll('.poll-option')[1].textContent.includes('2 · %100')`, 'iki oy');
    await press(b, '.poll-option', 'Pazartesi'); await a.until(`document.querySelectorAll('.poll-option')[1].textContent.includes('1 · %50')`, 'oy taşındı'); await sleep(200);
    for (const [p, n] of [[a, 'sunucu'], [b, 'sohbet'], [c, 'calisma']]) await p.shot(`extra-06-anket-${n}`); }, c);
  await step('B grup kurar, A ve C katılır', async () => {
    await b.goto(APP + '/'); await b.clickSel('.new-menu > button'); await press(b, '.menu button', 'Yeni grup'); await b.waitFor('.modal');
    await b.type('.modal input', 'Proje ekibi'); await tick(b, '.pick-row', 'Ayla'); await tick(b, '.pick-row', 'Cem'); await b.shot('extra-07-grup-kur');
    await press(b, '.modal button.primary', 'grubu kur'); await b.waitText('Grubun başlangıcı'); await say(b, 'Grup hazır!');
    await press(c, '.dm-item', 'Proje ekibi'); await inView(c, 'Grup hazır!'); await say(c, 'Harika');
    await a.goto(APP + '/'); await press(a, '.dm-item', 'Proje ekibi'); await inView(a, 'Harika');
    await b.waitFor('.message.with-author'); await b.shot('extra-08-grup-sohbet'); await a.shot('extra-08-grup-sunucu'); await c.shot('extra-08-grup-calisma'); }, b);
  await step('A mesajı gruptan kanala iletir', async () => {
    await action(a, 'Harika', 'İlet'); await a.waitFor('.pick-row'); await a.type('.modal input[type=search]', 'kulüb'); await tick(a, '.pick-row', srv.channels[0].name);
    await a.shot('extra-09-ilet'); await press(a, '.modal button.primary', '1 yere ilet'); await a.waitText('Mesaj 1 yere iletildi');
    await a.goto(room); await a.until(`[...document.querySelectorAll('.message')].some(m => m.textContent.includes('İletildi') && m.textContent.includes('Harika'))`, 'iletilen mesaj'); }, a);
  await step('Grup bilgisi: ad değişir, B çıkarır, C ayrılır', async () => {
    await b.clickSel('.header-person'); await b.waitFor('.modal'); await b.type('.modal input', 'Dönem projesi'); await press(b, '.modal button', 'Kaydet');
    await c.waitText('Dönem projesi'); await b.shot('extra-10-grup-bilgisi');
    await c.clickSel('.header-person'); await press(c, '.modal button', 'Gruptan ayrıl'); await press(c, '.modal button', 'Evet, ayrıl'); await c.until(`location.pathname === '/friends'`, 'arkadaşlara döner');
    await c.until(`!document.querySelector('.channel-sidebar').textContent.includes('Dönem projesi')`, 'listeden kalkar');
    await b.until(`document.querySelectorAll('.modal .pick-row').length === 2`, 'iki kişi kaldı'); await b.clickSel('.modal [aria-label="Kapat"]'); }, b);
  await step('Dosyalar sekmesi', async () => {
    const img = (await ub.upload('resim.png', 'image/png', PNG)).body, txt = (await ub.upload('rapor.txt', 'text/plain', 'x')).body;
    await post(ub, '', { attachments: [img.id, txt.id] });
    await c.goto(room); await c.clickSel('.header-tools [title="Mesajlarda ara"]'); await press(c, '.side-drawer [role=tab]', 'Dosyalar');
    await c.waitFor('.media-grid img'); await c.waitText('rapor.txt'); await c.shot('extra-11-dosyalar'); }, c);
  await step('Açık tema ve dar ekran', async () => {
    await ub.call('PATCH', '/users/me/settings', { theme: 'light' }); await uc.call('PATCH', '/users/me/settings', { theme: 'light' });
    await b.c.cmd('Emulation.setDeviceMetricsOverride', { width: 400, height: 800, deviceScaleFactor: 1, mobile: false });
    await b.goto(room); await b.waitFor('.poll'); await b.shot('extra-12-dar'); await b.clickSel('.header-tools [title="Mesajlarda ara"]'); await b.type('.drawer-search input', 'sunum'); await results(b, 1); await b.shot('extra-13-dar-arama');
    await b.clickSel('.side-drawer .result'); await b.until(`!document.querySelector('.side-drawer')`, 'dar ekranda panel kapanır');
    await c.goto(room); await c.waitFor('.poll'); await c.shot('extra-14-acik'); }, b);
  for (const p of [a, b, c]) if (p.logs.length) fail(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
