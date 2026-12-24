// Erişilebilirlik ve telefon: Sunucu düzeni telefonda tek panel; klavyeyle içeriğe atlama; yüksek kontrast tema.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080', q = JSON.stringify;
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('a11a'), ub = await user('a11b'), uc = await user('a11c');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout, theme: 'dark' });
}
const srv = (await ua.call('POST', '/servers', { name: 'Telefon Kulübü' })).body, S = srv.id, ch = srv.channels[0].id;
await ua.call('POST', `/servers/${S}/channels`, { name: 'duyurular', kind: 'text', category_id: null });
const { code } = (await ua.call('POST', `/servers/${S}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
await ub.call('POST', `/channels/${ch}/messages`, { content: 'Telefondan da görünüyor mu?' });
const dm = (await ub.call('POST', '/conversations', { user_id: ua.id })).body;
await ub.call('POST', `/channels/${dm.id}/messages`, { content: 'Özelden selam' });
const open = async (name, u, url, sel, size) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  if (size) await p.c.cmd('Emulation.setDeviceMetricsOverride', { width: size[0], height: size[1], deviceScaleFactor: 1, mobile: false });
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true }); await p.goto(url); await p.waitFor(sel); return p;
};
const shown = (p, sel) => p.js(`(() => { const e = document.querySelector(${q(sel)}); return !!e && e.getClientRects().length > 0; })()`);
const fits = p => p.until(`document.documentElement.scrollWidth <= innerWidth`, 'yatay taşma yok');

let a, b, c;
try {
  a = await open('A', ua, `${APP}/`, '.ui-server .server-rail', [390, 800]);
  await step('Telefonda ana sayfa: şerit ve sohbet listesi, içerik gizli', async () => {
    await a.waitFor('.dm-list'); if (!(await shown(a, '.channel-sidebar')) || !(await shown(a, '.server-rail'))) fail('liste görünmüyor');
    if (await shown(a, '.server-pane > .channel-view')) fail('içerik görünüyor'); await fits(a); await sleep(200); await a.shot('tel-01-ana'); }, a);
  await step('Sunucuyu açınca kanal listesi; kanala girince sadece sohbet ve geri düğmesi', async () => {
    await a.clickSel(`.server-rail a[href="/servers/${S}"]`); await a.until(`location.pathname === '/servers/${S}'`, 'kanala atlamadı');
    await a.waitFor('.channel-list .channel-item'); if (await shown(a, '.server-pane > .channel-view')) fail('boş içerik görünüyor');
    await sleep(200); await a.shot('tel-02-kanallar');
    await a.click('genel', '.channel-list a'); await a.waitFor('.composer textarea'); await a.waitText('Telefondan da görünüyor mu?');
    if (await shown(a, '.server-rail') || await shown(a, '.channel-sidebar')) fail('liste hâlâ görünüyor');
    if (!(await shown(a, '.channel-header .back-link'))) fail('geri düğmesi yok');
    await a.type('.composer textarea', 'Evet, tek panel!'); await a.key('Enter', 'Enter', 13); await a.waitFor('.message:not(.pending) .message-content');
    await fits(a); await sleep(200); await a.shot('tel-03-kanal');
    await a.clickSel('.channel-header .back-link'); await a.until(`location.pathname === '/servers/${S}'`, 'geri'); await a.waitFor('.channel-list'); }, a);
  await step('Sohbet: listeden açılır, geri dönülür', async () => {
    await a.goto(`${APP}/`); await a.waitFor('.dm-list a'); await a.clickSel('.dm-list a'); await a.waitText('Özelden selam');
    if (await shown(a, '.channel-sidebar')) fail('dm listesi görünüyor'); await sleep(200); await a.shot('tel-04-dm');
    await a.clickSel('.channel-header .back-link'); await a.waitFor('.dm-list'); if (await shown(a, '.server-pane > .channel-view')) fail('geri dönmedi'); }, a);
  await step('Telefonda üye listesi, yan panel ve ayarlar sığar', async () => {
    await a.goto(`${APP}/servers/${S}/channels/${ch}`); await a.waitFor('.composer textarea');
    await a.clickSel('.channel-header [title="Yanıt dizileri"], .channel-header button[title*="Diziler"], .channel-header .threads-button').catch(() => {});
    await sleep(300); await fits(a); await a.shot('tel-05-panel');
    await a.goto(`${APP}/settings`); await a.waitFor('.settings-nav'); await fits(a); await a.shot('tel-06-ayarlar'); }, a);
  b = await open('B', ub, `${APP}/servers/${S}/channels/${ch}`, '.composer textarea');
  await step('Klavye: ilk Tab "İçeriğe atla", Enter yazma kutusuna götürür; mesaj işlemleri odakla görünür', async () => {
    await b.c.cmd('Page.bringToFront'); await b.js(`(() => { const r = document.querySelector('.root'); r.tabIndex = -1; r.focus(); r.removeAttribute('tabindex'); })()`);
    await b.key('Tab', 'Tab', 9);
    await b.until(`document.activeElement?.classList.contains('skip-link')`, 'ilk Tab atlama bağlantısında değil');
    await sleep(150); await b.shot('klavye-01-atla');
    await b.c.cmd('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' }); await b.c.cmd('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
    await b.until(`document.activeElement?.matches('.composer textarea')`, 'yazma kutusuna gitmedi');
    if (await b.js(`document.querySelector('.message-list').getAttribute('role')`) !== 'log') fail('mesaj listesi log değil');
    await b.js(`[...document.querySelector('.message:not(.pending) .message-actions').querySelectorAll('button')].find(x => x.getClientRects().length).focus()`);
    await sleep(400);
    const st = await b.js(`(() => { const m = document.querySelector('.message:not(.pending) .message-actions'); return [document.activeElement?.outerHTML.slice(0, 80), m.contains(document.activeElement), getComputedStyle(m).opacity].join(' ~ '); })()`);
    if (!st.endsWith('~ 1')) fail('odakta işlemler görünmüyor: ' + st); }, b);
  await step('Yüksek kontrast: Görünüm ayarından seçilir, üç düzende uygulanır', async () => {
    await b.goto(`${APP}/settings`); await b.waitFor('.settings-nav');
    await b.click('Görünüm', '.settings-nav button, .settings-nav .chat-row'); await b.click('Yüksek kontrast', 'button');
    await b.until(`document.querySelector('.root').classList.contains('theme-contrast')`, 'tema yok');
    if ((await ub.call('GET', '/users/me')).body.settings.theme !== 'contrast') fail('kaydedilmedi');
    await sleep(200); await b.shot('kontrast-01-ayar');
    await b.goto(`${APP}/servers/${S}/channels/${ch}`); await b.waitFor('.message-content'); await sleep(300); await b.shot('kontrast-02-sohbet');
    const bg = await b.js(`getComputedStyle(document.querySelector('.root')).backgroundColor`); if (bg !== 'rgb(0, 0, 0)') fail('zemin siyah değil: ' + bg);
    for (const u of [ua, uc]) await u.call('PATCH', '/users/me/settings', { theme: 'contrast' });
    await a.c.cmd('Emulation.clearDeviceMetricsOverride'); await a.goto(`${APP}/servers/${S}/channels/${ch}`); await a.waitFor('.message-content'); await sleep(300); await a.shot('kontrast-03-sunucu');
    c = await open('C', uc, `${APP}/servers/${S}/channels/${ch}`, '.message-content'); await sleep(300); await c.shot('kontrast-04-calisma-alani'); }, b);
  await step('Çalışma alanı telefonda eskisi gibi: sunucuya girince ilk kanal açılır', async () => {
    await uc.call('PATCH', '/users/me/settings', { theme: 'dark' });
    await c.c.cmd('Emulation.setDeviceMetricsOverride', { width: 390, height: 800, deviceScaleFactor: 1, mobile: false });
    await c.goto(`${APP}/servers/${S}`); await c.waitFor('.channel-item'); await sleep(300); await fits(c); await c.shot('tel-07-calisma-alani'); }, c);
  for (const p of [a, b, c]) if (p?.logs.length) throw new Error(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
