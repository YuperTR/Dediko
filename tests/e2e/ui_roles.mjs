// Roller, kanal izinleri ve moderasyon: arayüzden. A (sahip) Sunucu, B (moderatör) Sohbet, C (üye) Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = 'http://localhost:8080';
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('rola'), ub = await user('rolb'), uc = await user('rolc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
const srv = (await ua.call('POST', '/servers', { name: 'Rol Testi' })).body, S = srv.id;
const { code } = (await ua.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const ch = srv.channels[0].id, room = `${APP}/servers/${S}/channels/${ch}`, settings = `${APP}/servers/${S}/settings`;
const open = async (name, u, url, sel) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: 'http://localhost:3000', httpOnly: true });
  await p.goto(url); await p.waitFor(sel); return p;
};
const q = s => JSON.stringify(s);
// Metni içeren ilk elemana basar.
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} (${sel})`);
const tick = (p, label) => p.until(`(() => { const e = [...document.querySelectorAll('label.toggle')].find(e => e.textContent.includes(${q(label)}))?.querySelector('input'); if (!e || e.disabled) return false; e.click(); return true; })()`, label);
const gone = (p, sel) => p.until(`!document.querySelector(${q(sel)})`, `${sel} kaybolmalı`);
const enter = p => p.key('Enter', 'Enter', 13);
const say = async (p, text) => { await p.type('.composer textarea', text); await enter(p); };

let a, b, c;
try {
  c = await open('C', uc, room, '.composer textarea'); b = await open('B', ub, room, '.composer textarea');
  a = await open('A', ua, settings, '.settings-frame');
  await step('A renkli "Moderatör" rolü oluşturur', async () => {
    await press(a, '.settings-nav button', 'Roller'); await press(a, 'button', 'Rol oluştur'); await a.waitFor('.role-editor');
    await a.type('.role-editor input[maxlength="50"]', 'Moderatör'); await a.clickSel('.swatch[title="#2fa89a"]');
    for (const l of ['Üyeleri at', 'Üyeleri yasakla', 'Üyeleri sustur', 'Mesajları yönet', 'Duyuru yayınla']) await tick(a, l);
    await a.shot('roles-01-duzenleyici'); await a.click('Kaydet'); await a.waitText('Kaydedildi');
    await a.clickSel('button[title="Rollere dön"]'); await press(a, 'button', 'Rol oluştur'); await a.waitFor('.role-editor');
    await a.type('.role-editor input[maxlength="50"]', 'Çekirdek Ekip'); await a.clickSel('.swatch[title="#e8833a"]');
    await a.click('Kaydet'); await a.waitText('Kaydedildi'); await a.clickSel('button[title="Rollere dön"]');
    await a.until(`document.querySelectorAll('.role-row').length === 3 && document.querySelector('.role-row').textContent.includes('Moderatör')`, 'üç rol'); }, a);
  await step('Sıra değişir ve geri alınır', async () => {
    const first = t => a.until(`document.querySelector('.role-row').textContent.includes(${q(t)}) && !document.querySelector('.role-row [title="Aşağı taşı"]').disabled`, t + ' üstte');
    await a.clickSel('.role-row [title="Aşağı taşı"]'); await first('Çekirdek'); await a.clickSel('.role-row [title="Aşağı taşı"]'); await first('Moderatör');
    await a.shot('roles-02-liste'); }, a);
  await step('A, üyeler bölümünden B’ye rol verir; adı herkeste renklenir', async () => {
    await press(a, '.settings-nav button', 'Üyeler'); await press(a, '.settings-content .member', 'Bora'); await a.waitFor('.role-add');
    const id = await a.js(`[...document.querySelectorAll('.role-add option')].find(o => o.textContent === 'Moderatör').value`);
    await a.select('.role-add', id); await a.until(`document.querySelector('.modal .role-chip')?.textContent.includes('Moderatör')`, 'rol rozeti');
    await a.shot('roles-03-uye'); await a.clickSel('.modal [aria-label="Kapat"]');
    await say(b, 'ben moderatörüm'); await c.until(`document.querySelector('.message-author.role-color')?.textContent === 'Bora'`, 'renkli ad'); }, a);
  await step('Özel kanal: sadece seçilen rol görür', async () => {
    await a.goto(room); await a.waitFor('.composer textarea'); await a.serverMenu('Kanal oluştur'); await a.waitFor('.modal');
    await a.type('.modal input[placeholder="yeni-kanal"]', 'yonetim'); await tick(a, 'Özel kanal'); await tick(a, 'Moderatör');
    await a.js(`document.querySelector('.channel-permissions').open = true`); await a.shot('roles-04-ozel-kanal');
    await press(a, '.modal button.primary', 'Oluştur'); await a.waitText('#yonetim kanalına hoş geldin');
    await say(a, 'gizli karar');
    await b.goto(`${APP}/servers/${S}`); await b.waitText('yonetim'); await sleep(400);
    if (await c.js(`document.body.textContent.includes('yonetim')`)) fail('C özel kanalı görüyor'); }, a);
  await step('Rol verilince kanal C’de anında çıkar, alınınca kaybolur', async () => {
    const mod = (await ua.call('GET', `/servers/${S}`)).body.roles[0].id;
    await ua.call('PUT', `/servers/${S}/members/${uc.id}/roles/${mod}`); await c.waitText('yonetim');
    await press(c, '.channel-item a', 'yonetim'); await c.waitText('gizli karar');
    await ua.call('DELETE', `/servers/${S}/members/${uc.id}/roles/${mod}`); await c.waitGone('yonetim'); await c.waitText('#genel kanalına hoş geldin'); }, c);
  await step('@rol önerilir, adıyla görünür ve sayaç artar', async () => {
    await a.goto(`${APP}/friends`); await a.goto(room); await a.waitFor('.composer textarea');
    await b.goto(`${APP}/`); await b.waitText('Rol Testi');
    await a.type('.composer textarea', 'selam @mod'); await a.waitText('Bu roldeki herkese haber ver'); await a.shot('roles-05-oneri'); await enter(a);
    await a.until(`document.querySelector('.composer textarea').value === 'selam @moderatör '`, 'öneri seçilir'); await enter(a);
    await c.until(`document.querySelector('.mention.role-mention')?.textContent === '@Moderatör'`, 'rol adı');
    await b.until(`!!document.querySelector('.mention-badge')`, 'B anıldı'); }, a);
  await step('Kanalda @herkes’e yazma yasağı: C yazamaz, B yazabilir', async () => {
    await a.clickSel('.channel-item.active [title="Kanalı düzenle"]'); await a.waitFor('.modal'); await a.js(`document.querySelector('.channel-permissions').open = true`);
    await a.until(`(() => { const r = [...document.querySelectorAll('.permission-row')].find(r => r.textContent.startsWith('Mesaj gönder')); r?.querySelectorAll('button')[0].click(); return !!r; })()`, 'yasak');
    await a.until(`!!document.querySelector('.permission-row .deny')`, 'yasak seçili');
    const mod = await a.js(`[...document.querySelectorAll('.channel-permissions option')].find(o => o.textContent === 'Moderatör').value`); await a.select('.channel-permissions select', mod);
    await a.until(`!document.querySelector('.permission-row .deny')`, 'rol değişti');
    await a.js(`[...document.querySelectorAll('.permission-row')].find(r => r.textContent.startsWith('Mesaj gönder')).querySelectorAll('button')[2].click()`);
    await a.until(`!!document.querySelector('.permission-row .allow')`, 'izin seçili');
    await a.shot('roles-06-kanal-izinleri'); await press(a, '.modal button.primary', 'Kaydet'); await gone(a, '.modal');
    await c.waitText('Bu kanala yazma iznin yok'); await b.goto(room); await b.waitFor('.composer textarea');
    await ua.call('PATCH', `/channels/${ch}`, { overrides: [] }); await c.waitFor('.composer textarea'); }, a);
  await step('B (moderatör, Sohbet düzeni) C’yi susturur; C’nin kutusu kapanır', async () => {
    await b.clickSel('.header-person'); await press(b, '.info-pane .member', 'Cem'); await b.waitFor('.moderation'); await b.shot('roles-07-moderasyon');
    await b.click('Sustur'); await b.waitText('Zaman aşımında'); await c.waitText('Zaman aşımındasın'); await c.shot('roles-08-susturuldu');
    await b.click('Susturmayı kaldır'); await c.waitFor('.composer textarea'); }, b);
  await step('B başkasının mesajını silebilir', async () => {
    await say(c, 'silinecek söz'); await b.clickSel('.modal [aria-label="Kapat"]'); await b.waitText('silinecek söz');
    await b.until(`(() => { const m = [...document.querySelectorAll('.message')].find(m => m.textContent.includes('silinecek söz')); const x = m?.querySelector('[title="Sil"]'); x?.click(); return !!x; })()`, 'sil düğmesi');
    await b.waitFor('.modal'); await press(b, '.modal button', 'Sil'); await c.waitGone('silinecek söz'); }, b);
  await step('B, C’yi yasaklar; C ana sayfaya düşer ve dönemez', async () => {
    await press(b, '.info-pane .member', 'Cem'); await b.waitFor('.moderation'); await b.click('Yasakla'); await b.type('.moderation input', 'spam'); await press(b, '.moderation form button', 'Yasakla');
    await b.until(`![...document.querySelectorAll('.info-pane .member')].some(m => m.textContent.includes('Cem'))`, 'Cem listeden çıkar');
    await c.until(`!location.pathname.includes('/servers/')`, 'C ana sayfada');
    await c.goto(`${APP}/invite/${code}`); await c.waitText('Rol Testi'); await press(c, 'button', 'atıl'); await c.waitText('yasaklandın'); await c.shot('roles-09-yasakli'); }, b);
  await step('A yasaklılar listesinden yasağı kaldırır', async () => {
    await a.goto(settings); await a.waitFor('.settings-frame'); await press(a, '.settings-nav button', 'Yasaklılar'); await a.waitText('Sebep: spam'); await a.shot('roles-10-yasaklilar');
    await press(a, 'button', 'Yasağı kaldır'); await a.waitText('Yasaklı kimse yok'); }, a);
  await step('B ayarlarda sadece yetkili olduğu bölümleri görür', async () => {
    await b.goto(settings); await b.waitFor('.settings-nav button');
    const tabs = await b.js(`[...document.querySelectorAll('.settings-nav .member-name')].map(e => e.textContent).join()`);
    if (tabs !== 'Üyeler,Yasaklılar,Topluluktan ayrıl') fail('bölümler: ' + tabs); await b.shot('roles-11-moderator-ayarlar'); }, b);
  await step('Konsolda hata yok', async () => { const logs = [a, b, c].flatMap(p => p.logs); if (logs.length) fail(logs.join(' | ')); });
} catch { process.exitCode = 1; } finally { env.proc.kill(); }
process.exit();
