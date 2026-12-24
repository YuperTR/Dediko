// Otomatik moderasyon ve denetim kaydı: arayüzden. A (sahip) Sunucu, B (üye) Sohbet, C (moderatör, kaydı görür) Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080', q = JSON.stringify;
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('auia'), ub = await user('auib'), uc = await user('auic');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
const srv = (await ua.call('POST', '/servers', { name: 'Kural Testi' })).body, S = srv.id, ch = srv.channels[0].id;
const { code } = (await ua.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const mod = (await ua.call('POST', `/servers/${S}/roles`, { name: 'Yönetici', color: '#3366ff', permissions: 1 << 1 })).body;
await ua.call('PUT', `/servers/${S}/members/${uc.id}/roles/${mod.id}`);
const room = `${APP}/servers/${S}/channels/${ch}`, settings = `${APP}/servers/${S}/settings`;
const open = async (name, u, url, sel) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true }); await p.goto(url); await p.waitFor(sel); return p;
};
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} basılamadı`);
const tick = (p, label) => p.until(`(() => { const e = [...document.querySelectorAll('label.toggle')].find(e => e.textContent.includes(${q(label)}))?.querySelector('input'); if (!e) return false; e.click(); return true; })()`, `${label} seçilemedi`);
const say = async (p, text) => { await p.type('.composer textarea', text); await p.key('Enter', 'Enter', 13); };
const rows = p => p.js(`[...document.querySelectorAll('.audit-row')].map(r => r.textContent)`);

let a, b, c;
try {
  [a, b, c] = await Promise.all([open('A', ua, settings, '.settings-frame'), open('B', ub, room, '.composer textarea'), open('C', uc, settings, '.settings-nav')]);
  await step('A kuralları kaydeder: yasaklı kelime ve bağlantı', async () => {
    await press(a, '.settings-nav button', 'Otomatik moderasyon'); await a.waitFor('.automod textarea');
    await a.type('.automod textarea', 'kötü\n aptal* \nKÖTÜ'); await tick(a, 'Bağlantıları engelle'); await a.shot('kural-01-ayarlar');
    await press(a, '.automod button', 'Kaydet'); await a.waitText('Kaydedildi');
    if (await a.js(`document.querySelector('.automod textarea').value`) !== 'kötü\naptal*') fail('kelimeler temizlenmedi'); }, a);
  await step('B yasaklı kelime yazar: gönderilmez, nedenini görür; temiz mesaj gider', async () => {
    await say(b, 'Bu çok kötü oldu'); await b.waitText('yasaklı bir kelime var'); await b.waitFor('.message.failed'); await b.shot('kural-02-engellendi');
    await b.click('Sil', '.message-failed button'); await b.until(`!document.querySelector('.message.failed')`, 'silinir');
    await say(b, 'aptallık etme'); await b.waitText('yasaklı bir kelime var'); await b.click('Sil', '.message-failed button'); await b.until(`!document.querySelector('.message.failed')`, 'silinir');
    await say(b, 'şuna bak https://ornek.com'); await b.waitText('bağlantı paylaşılamıyor'); await b.click('Sil', '.message-failed button');
    await say(b, 'Herkese merhaba'); await b.until(`[...document.querySelectorAll('.message:not(.pending)')].some(m => m.textContent.includes('Herkese merhaba'))`, 'temiz mesaj'); }, b);
  await step('Kayıtta kim ne yaptı; süzgeç ve yenileme', async () => {
    await press(a, '.settings-nav button', 'Denetim kaydı'); await a.waitFor('.audit-row');
    const list = await rows(a);
    if (!list[0].includes('Otomatik moderasyon') || !list[0].includes('Bora') || !list[0].includes('bağlantı') || !list[1].includes('yasaklı kelime: aptal*') || !list[2].includes('yasaklı kelime: kötü')) fail('engeller: ' + q(list.slice(0, 2)));
    if (!list.some(r => r.includes('Ayla') && r.includes('otomatik moderasyonu değiştirdi: yasaklı kelimeler, bağlantılar'))) fail('kural değişikliği yok');
    if (!list.some(r => r.includes('rol verdi: Yönetici · Cem'))) fail('rol verme yok: ' + q(list));
    await a.shot('kural-03-kayit');
    await a.js(`(() => { const s = document.querySelector('.audit-head select'); s.value = 'role_created'; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await a.until(`(() => { const r = [...document.querySelectorAll('.audit-row')]; return r.length === 1 && r[0].textContent.includes('rol oluşturdu: Yönetici'); })()`, 'süzgeç');
    await ua.call('POST', `/servers/${S}/channels`, { name: 'yeni', kind: 'text', category_id: null });
    await a.js(`(() => { const s = document.querySelector('.audit-head select'); s.value = ''; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await a.until(`document.querySelector('.audit-row')?.textContent.includes('kanal oluşturdu: #yeni')`, 'süzgeç kalkınca hepsi'); }, a);
  await step('Sunucuyu yöneten moderatör de görür, kendisi kurala takılmaz; üye bölümleri görmez', async () => {
    await press(c, '.settings-nav button', 'Denetim kaydı'); await c.waitFor('.audit-row'); await c.shot('kural-04-calisma-alani');
    await b.goto(`${APP}/servers/${S}/settings`); await b.waitFor('.settings-nav');
    if (await b.js(`document.querySelector('.settings-nav').textContent.includes('Denetim')`)) fail('üye kaydı görüyor');
    await ua.call('PUT', `/servers/${S}/members/${uc.id}/roles/${(await ua.call('POST', `/servers/${S}/roles`, { name: 'Temizlikçi', permissions: 1 << 13 })).body.id}`);
    await c.goto(room); await c.waitFor('.composer textarea'); await say(c, 'kötü ama muafım'); await c.until(`[...document.querySelectorAll('.message:not(.pending)')].some(m => m.textContent.includes('muafım'))`, 'moderatör muaf'); }, c);
  await step('Spam: aynı mesaj üçüncü kez gitmez', async () => {
    await ua.call('PUT', `/servers/${S}/automod`, { words: [], block_links: false, spam: true, max_mentions: null });
    await b.goto(room); await b.waitFor('.composer textarea');
    for (const _ of [1, 2]) { await say(b, 'tekrar tekrar'); await sleep(300); }
    await say(b, 'tekrar tekrar'); await b.waitText('aynı mesajı tekrar tekrar'); }, b);
  await step('Dar ekran ve açık tema', async () => {
    await ua.call('PATCH', '/users/me/settings', { theme: 'light' }); await a.c.cmd('Emulation.setDeviceMetricsOverride', { width: 400, height: 800, deviceScaleFactor: 1, mobile: false });
    await a.goto(settings); await a.waitFor('.settings-nav'); await press(a, '.settings-nav button', 'Denetim kaydı'); await a.waitFor('.audit-row'); await sleep(300); await a.shot('kural-05-dar');
    await a.until(`document.documentElement.scrollWidth <= 400`, 'taşma yok'); }, a);
  for (const p of [a, b, c]) if (p.logs.length) throw new Error(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
