// Birebir sesli ve görüntülü arama: gerçek WebRTC, sahte kamera ve mikrofonla. A Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = 'http://localhost:8080';
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('cala'), ub = await user('calb'), uc = await user('calc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
for (const [x, y] of [[ua, ub], [ua, uc], [ub, uc]]) { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); }
const dm = async (x, y, text) => { const id = (await x.call('POST', '/conversations', { user_id: y.id })).body.id; await x.call('POST', `/channels/${id}/messages`, { content: text }); return id; };
const ab = await dm(ua, ub, 'Müsait misin?'), ac = await dm(ua, uc, 'Selam'), bc = await dm(ub, uc, 'Merhaba');
const open = async (name, u, url) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: 'http://localhost:3000', httpOnly: true });
  await p.goto(url); await p.waitFor('.message'); return p;
};
const status = (p, text) => p.until(`document.querySelector('.call-window [role=status]')?.textContent.includes(${JSON.stringify(text)})`, 'durum: ' + text, 20000);
const talking = p => p.until(`/^\\d+:\\d\\d$/.test(document.querySelector('.call-window [role=status]')?.textContent ?? '')`, 'süre sayacı', 20000);
const none = p => p.until(`!document.querySelector('.call-window, .call-incoming')`, 'arama penceresi kapanır');
const video = p => p.until(`(() => { const v = document.getElementById('call-remote'); return v && !v.classList.contains('off') && v.videoWidth > 2 && v.currentTime > 0; })()`, 'karşı görüntü');
const audio = p => p.until(`(() => { const t = document.getElementById('call-remote')?.srcObject?.getAudioTracks()[0]; return t && !t.muted && t.readyState === 'live'; })()`, 'karşı ses');

let a, b, c, b2;
try {
  [a, b, c, b2] = [await open('A', ua, `${APP}/dm/${ab}`), await open('B', ub, `${APP}/dm/${ab}`), await open('C', uc, `${APP}/dm/${ac}`), await open('B2', ub, `${APP}/dm/${bc}`)];
  await step('A sesli arar, B açar; B’nin diğer sekmesi susar, ses akar', async () => {
    await a.clickSel('[title="Sesli ara"]'); await status(a, 'Aranıyor'); await b.waitFor('.call-incoming'); await b2.waitFor('.call-incoming');
    await a.shot('arama-01-ariyor'); await b.shot('arama-02-gelen'); await b.clickSel('.call-incoming [title="Aç"]');
    await b2.until(`!document.querySelector('.call-incoming')`, 'diğer sekme susar');
    await talking(a); await talking(b); await audio(a); await audio(b); await a.shot('arama-03-sesli-sunucu'); await b.shot('arama-03-sesli-sohbet'); }, a);
  await step('Mikrofon kapanınca karşı taraf görür; kamera sonradan açılır', async () => {
    await a.clickSel('.call-window [title="Mikrofonu kapat"]'); await b.waitFor('.call-tile:not(.own) .call-name .icon');
    await a.clickSel('.call-window [title="Mikrofonu aç"]'); await b.until(`!document.querySelector('.call-tile:not(.own) .call-name .icon')`, 'mikrofon açıldı');
    await b.clickSel('.call-window [title="Kamerayı aç"]'); await video(a); await a.shot('arama-04-kamera-sunucu');
    await b.clickSel('.call-window [title="Kamerayı kapat"]'); await a.until(`document.getElementById('call-remote').classList.contains('off')`, 'kamera kapandı'); }, a);
  await step('Arama sırasında gezilebilir ve küçültülebilir; üçüncü kişi meşgul görür', async () => {
    await a.click('Arkadaşlar', 'a'); await a.until(`location.pathname === '/friends'`, 'arkadaşlar'); await talking(a); await audio(a);
    await a.clickSel('.call-window [title="Küçült"]'); await a.waitFor('.call-window.minimized'); await a.shot('arama-05-kucuk');
    await c.clickSel('[title="Sesli ara"]'); await status(c, 'Başka bir aramada'); await talking(a); }, a);
  await step('B kapatır, iki taraf da biter', async () => {
    await b.clickSel('.call-window [title="Aramayı bitir"]'); await none(b); await status(a, 'Arama bitti'); await none(a); await none(c); }, a);
  await step('C görüntülü arar, A kamerayla açar', async () => {
    await c.clickSel('[title="Görüntülü ara"]'); await a.waitFor('.call-incoming'); await a.shot('arama-06-gelen-goruntulu'); await a.clickSel('[title="Kamerayla aç"]');
    await video(a); await video(c); await audio(c); await a.shot('arama-07-goruntulu-sunucu'); await c.shot('arama-07-goruntulu-calisma'); }, c);
  await step('Sekme kapanınca karşı taraf beklemez', async () => { await a.goto('about:blank'); await status(c, 'Arama bitti'); await none(c); }, c);
  await step('Reddetme ve vazgeçme', async () => {
    await a.goto(`${APP}/dm/${ac}`); await a.waitFor('.message'); await c.clickSel('[title="Sesli ara"]'); await a.clickSel('.call-incoming [title="Reddet"]'); await status(c, 'reddedildi'); await none(a); await none(c);
    await c.clickSel('[title="Sesli ara"]'); await a.waitFor('.call-incoming'); await c.clickSel('.call-window [title="Vazgeç"]'); await none(c); await status(a, 'Cevapsız arama'); await none(a); }, c);
  await step('Sohbet düzeninde ve dar ekranda görüntülü', async () => {
    await b.c.cmd('Emulation.setDeviceMetricsOverride', { width: 400, height: 800, deviceScaleFactor: 1, mobile: false });
    await b2.goto('about:blank'); await b.goto(`${APP}/dm/${bc}`); await b.waitFor('.message'); await b.clickSel('[title="Görüntülü ara"]'); await c.clickSel('[title="Kamerayla aç"]'); await video(b); await b.shot('arama-08-dar');
    await b.c.cmd('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false }); await sleep(400); await b.shot('arama-08-sohbet');
    await b.clickSel('.call-window [title="Aramayı bitir"]'); await none(c); }, b);
  for (const p of [a, b, c]) if (p.logs.length) fail(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
