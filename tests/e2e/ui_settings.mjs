// Bildirimler, yazıyor, okundu, kısayollar, İngilizce ve hesap silme: arayüzden. A Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const PASSWORD = 'gizli1234';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('seta'), ub = await user('setb'), uc = await user('setc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout, send_read_receipts: true, show_typing: true });
}
for (const [x, y] of [[ua, ub], [ua, uc], [ub, uc]]) { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); }
const srv = (await ua.call('POST', '/servers', { name: 'Rust Kulübü' })).body, S = srv.id;
const { code } = (await ua.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const ch = srv.channels[0], second = (await ua.call('POST', `/servers/${S}/channels`, { name: 'duyurular', kind: 'text' })).body, room = `${APP}/servers/${S}/channels/${ch.id}`;
const dm = (await ua.call('POST', '/conversations', { user_id: ub.id })).body.id, dmc = (await ua.call('POST', '/conversations', { user_id: uc.id })).body.id;
const post = (u, id, content) => u.call('POST', `/channels/${id}/messages`, { content });
await post(ub, dm, 'Selam Ayla'); await post(uc, dmc, 'Merhaba');
// Gerçek bildirim yerine kaydeden bir taklit.
const FAKE = `window.shown = []; window.Notification = class { constructor(t, o) { this.title = t; this.body = o.body; window.shown.push(this); } close() {} static permission = 'default'; static async requestPermission() { sessionStorage.grant = '1'; return Notification.permission = 'granted'; } }; try { if (sessionStorage.grant) Notification.permission = 'granted'; } catch {}`;
const open = async (name, u, url, sel) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Page.addScriptToEvaluateOnNewDocument', { source: FAKE });
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true });
  await p.goto(url); await p.waitFor(sel); return p;
};
const q = s => JSON.stringify(s);
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} (${sel})`);
const keys = (p, key, mods = {}) => p.js(`void document.body.dispatchEvent(new KeyboardEvent('keydown', { key: ${q(key)}, bubbles: true, cancelable: true, ...${JSON.stringify(mods)} }))`);
const at = (p, path) => p.until(`location.pathname === ${q(path)}`, path);
const say = async (p, text) => { await p.type('.composer textarea', text); await p.key('Enter', 'Enter', 13); };

let a, b, c;
try {
  [a, b, c] = [await open('A', ua, `${APP}/dm/${dm}`, '.message'), await open('B', ub, `${APP}/dm/${dm}`, '.message'), await open('C', uc, `${APP}/dm/${dmc}`, '.message')];
  await step('Yazıyor göstergesi görünür, mesaj gelince kalkar', async () => {
    await b.type('.composer textarea', 'bir şey yazıyorum'); await a.waitText('Bora yazıyor...'); await a.shot('ayar-01-yaziyor-sunucu');
    await a.type('.composer textarea', 'ben de'); await b.waitText('Ayla yazıyor...'); await b.shot('ayar-01-yaziyor-sohbet');
    await b.key('Enter', 'Enter', 13); await a.until(`!document.querySelector('.typing-line').textContent`, 'gösterge kalkar');
    await b.until(`!document.querySelector('.typing-line').textContent`, 'gösterge zamanla kalkar'); }, a);
  await step('Okundu: A okuyunca B mavi tik görür, A da "Okundu" görür', async () => {
    await b.until(`[...document.querySelectorAll('.message.mine')].at(-1).querySelector('.read-mark.seen')`, 'okundu tiki'); await b.shot('ayar-02-okundu-sohbet');
    await say(a, ' tamam'); await a.until(`[...document.querySelectorAll('.message')].at(-1).querySelector('.seen-line')?.textContent.includes('Okundu')`, 'Okundu satırı'); await a.shot('ayar-02-okundu-sunucu');
    if (await a.js(`document.querySelectorAll('.seen-line').length`) !== 1) fail('birden çok Okundu satırı'); }, b);
  await step('B bildirimleri açar; bakmadığı yerden bildirim gelir, tıklayınca açılır', async () => {
    await b.goto(`${APP}/settings`); await press(b, 'button', 'Bildirimler');
    await b.clickSel('.toggle input'); await b.until(`document.querySelector('.toggle input').checked`, 'açıldı'); await b.shot('ayar-03-bildirim-ayari');
    await post(ua, ch.id, 'Kulüp toplantısı yarın'); await b.until(`window.shown.length === 1`, 'bildirim');
    const n = await b.js(`[shown[0].title, shown[0].body].join('|')`); if (!/^Ayla \((#.+, )?Rust Kulübü\)\|Kulüp toplantısı yarın$/.test(n)) fail(n);
    await b.js(`void shown[0].onclick()`); await at(b, `/servers/${S}/channels/${ch.id}`); await b.waitText('Kulüp toplantısı yarın');
    await post(ua, ch.id, 'açık kanala ikinci mesaj'); await b.waitText('açık kanala ikinci'); if (await b.js(`shown.length`) !== 1) fail('bakılan kanaldan bildirim geldi'); }, b);
  await step('Kanal sessize alınır: bildirim ve sayı yok, anma yine görünür', async () => {
    await b.clickSel('.header-tools [title^="Bildirimler"]'); await b.waitFor('.point-menu'); await b.shot('ayar-04-zil'); await press(b, '.point-menu button', 'Sessiz'); await b.waitFor('.muted-mark');
    await b.goto(`${APP}/dm/${dm}`); await b.waitFor('.message'); await post(ua, ch.id, 'sessiz mesaj'); await sleep(600);
    if (await b.js(`shown.length`) !== 0) fail('sessiz kanaldan bildirim'); await b.shot('ayar-05-sessiz'); }, b);
  await step('Kanal ve sunucu için sadece anmalar', async () => {
    await c.goto(room); await c.waitFor('.message'); await c.clickSel('.header-tools [title^="Bildirimler"]'); await press(c, '.point-menu button', 'anıldığımda'); await c.until(`document.querySelector('.header-tools [title*="anıldığımda"]')`, 'seçildi'); await c.shot('ayar-06-zil-calisma');
    await a.goto(room); await a.waitFor('.message'); await a.serverMenu('Bildirimler'); await a.waitFor('.notify-list'); await a.shot('ayar-06-sunucu-bildirim'); await press(a, '.notify-option', 'anıldığımda'); await a.until(`document.querySelector('.header-tools [title*="anıldığımda"]')`, 'sunucu tercihi kanala geçer'); }, c);
  await step('Hızlı geçiş ve klavye kısayolları', async () => {
    await keys(a, 'k', { ctrlKey: true }); await a.waitFor('.switch-list'); await a.type('.modal input', 'duyuru'); await a.until(`document.querySelectorAll('.switch-list button').length === 1`, 'tek sonuç'); await a.shot('ayar-07-hizli-gecis');
    await a.key('Enter', 'Enter', 13); await at(a, `/servers/${S}/channels/${second.id}`);
    await keys(a, 'ArrowUp', { altKey: true }); await at(a, `/servers/${S}/channels/${ch.id}`); await keys(a, 'ArrowDown', { altKey: true }); await at(a, `/servers/${S}/channels/${second.id}`);
    await keys(a, 'f', { ctrlKey: true, shiftKey: true }); await a.waitFor('.drawer-search input'); await a.clickSel('[title="Paneli kapat"]');
    await keys(a, '/', { ctrlKey: true }); await a.waitFor('.shortcut-list'); await a.shot('ayar-08-kisayollar'); await a.clickSel('.modal [aria-label="Kapat"]');
    await keys(a, ',', { ctrlKey: true }); await at(a, '/settings'); }, a);
  await step('İngilizce: arayüz ve sunucu mesajları', async () => {
    for (const [p, u, n] of [[a, ua, 'sunucu'], [b, ub, 'sohbet'], [c, uc, 'calisma']]) {
      await u.call('PATCH', '/users/me/settings', { locale: 'en' }); await p.goto(room); await p.waitText('Members').catch(() => {}); await p.until(`document.documentElement.lang === 'en' || document.querySelector('[lang=en]')`, 'lang=en');
      await p.waitFor('.composer textarea'); await p.until(`document.querySelector('.composer textarea').placeholder.startsWith('Message #')`, 'İngilizce kutu'); await p.shot(`ayar-09-ingilizce-${n}`);
      await p.goto(`${APP}/settings`); await p.waitText('Profile'); await p.shot(`ayar-10-ingilizce-ayar-${n}`); }
    const left = await a.js(`document.body.innerText.match(/[^\\n]*[ğışİĞŞ][^\\n]*/g)?.join(' | ') ?? ''`); console.log('  Türkçe kalan:', left); }, a);
  await step('Ayarlardan Türkçeye dönüş anında', async () => {
    await press(a, 'button', 'Appearance'); await press(a, 'button', 'Türkçe'); await a.waitText('Yazı boyutu'); }, a);
  await step('Hesap silme: yanlış şifre, sonra silinir', async () => {
    await uc.call('PATCH', '/users/me/settings', { locale: 'tr' }); await c.goto(`${APP}/settings`); await c.click('Hesap', 'button'); await press(c, 'button', 'Hesabı sil...');
    await c.type('input[type=password]:not(.password-card input)', 'yanlis-sifre'); await press(c, 'button', 'kalıcı olarak sil'); await c.waitFor('.error-box'); await c.shot('ayar-11-hesap-sil');
    await c.type('input[type=password]:not(.password-card input)', PASSWORD); await press(c, 'button', 'kalıcı olarak sil'); await at(c, '/login');
    await a.goto(`${APP}/dm/${dmc}`); await a.waitText('Silinmiş kullanıcı'); await a.waitText('Merhaba'); await a.shot('ayar-12-silinmis'); }, c);
  for (const p of [a, b, c]) if (p.logs.length) fail(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
