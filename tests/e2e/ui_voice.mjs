// Sesli mesaj: sahte mikrofonla gerçek kayıt, dinleme ve oynatma. A Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = 'http://localhost:8080';
const env = await launch(OUT);
const fail = m => { throw new Error(m); };
const ua = await user('voa'), ub = await user('vob'), uc = await user('voc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
const srv = (await ua.call('POST', '/servers', { name: 'Rust Kulübü' })).body, { code } = (await ua.call('POST', `/servers/${srv.id}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const ch = srv.channels[0].id, room = `${APP}/servers/${srv.id}/channels/${ch}`;
await ua.call('POST', `/channels/${ch}/messages`, { content: 'Sesli mesaj deneyelim' });
const open = async (name, u) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: 'http://localhost:3000', httpOnly: true });
  await p.goto(room); await p.waitFor('.message'); return p;
};
const players = (p, n) => p.until(`document.querySelectorAll('.message .voice-player').length === ${n}`, `${n} sesli mesaj`);
const last = `[...document.querySelectorAll('.message .voice-player')].at(-1)`;

let a, b, c;
try {
  [a, b, c] = [await open('A', ua), await open('B', ub), await open('C', uc)];
  await step('A kaydeder, dinler, gönderir', async () => {
    await a.clickSel('.composer [title="Sesli mesaj"]'); await a.until(`document.querySelectorAll('.voice-live span').length > 20`, 'canlı dalga'); await a.shot('ses-01-kayit-sunucu');
    await a.clickSel('[title="Durdur ve dinle"]'); await a.waitFor('.voice-bar .voice-player'); await a.clickSel('.voice-bar [title="Oynat"]');
    await a.until(`document.querySelector('.voice-bar .played')`, 'önizleme çalar'); await a.shot('ses-02-dinleme');
    await a.clickSel('[title="Sesli mesajı gönder"]'); for (const p of [a, b, c]) await players(p, 1); await a.waitFor('.composer textarea'); }, a);
  await step('B (Sohbet düzeni) mikrofonla doğrudan gönderir; kutuya yazınca gönder düğmesi gelir', async () => {
    await b.type('.composer textarea', 'x'); await b.waitFor('.send-button[title="Gönder"]'); await b.type('.composer textarea', '');
    await b.clickSel('.send-button[title="Sesli mesaj kaydet"]'); await b.until(`document.querySelectorAll('.voice-live span').length > 12`, 'canlı dalga'); await b.shot('ses-03-kayit-sohbet');
    await b.clickSel('[title="Sesli mesajı gönder"]'); for (const p of [a, b, c]) await players(p, 2); }, b);
  await step('C oynatır, ileri sarar, hızlandırır; ikinci mesaj çalınca ilki durur', async () => {
    await c.js(`void document.querySelector('.message .voice-player .voice-play').click()`); await c.until(`(() => { const a = document.querySelector('.message audio'); return !a.paused && a.currentTime > 0.2; })()`, 'çalar');
    await c.js(`void document.querySelector('.message .voice-speed').click()`); await c.until(`document.querySelector('.message audio').playbackRate === 1.5`, 'hız');
    await c.shot('ses-04-calisma');
    await c.js(`void ${last}.querySelector('.voice-play').click()`); await c.until(`document.querySelector('.message audio').paused && !${last}.querySelector('audio').paused`, 'tek ses');
    await c.until(`${last}.querySelector('audio').paused && !${last}.querySelector('.played')`, 'bitince başa döner');
    await c.js(`void ${last}.querySelectorAll('.voice-wave span')[30].click()`); await c.until(`${last}.querySelectorAll('.played').length >= 29 && ${last}.querySelector('audio').currentTime > 0.3`, 'ileri sarma');
    // Firefox sadece süresi belli olan sesi sarabilir; bu testler Chromium'da çalıştığı için özelliğin kendisi denetlenir.
    await c.until(`(() => { const a = ${last}.querySelector('audio'); return isFinite(a.duration) && a.seekable.length === 1 && a.seekable.end(0) > 1; })()`, 'sarılabilir ses');
    await c.until(`${last}.querySelector('audio').paused`, 'biter'); await c.js(`void ${last}.querySelectorAll('.voice-wave span')[20].click()`);
    await c.until(`(() => { const a = ${last}.querySelector('audio'); return !a.paused && a.currentTime > 0.3; })()`, 'bittikten sonra ortasından çalar'); }, c);
  await step('Vazgeçince gönderilmez; mikrofon bırakılır', async () => {
    await c.js(`void (window.streams = [], navigator.mediaDevices.getUserMedia = (g => async o => { const s = await g.call(navigator.mediaDevices, o); window.streams.push(s); return s; })(navigator.mediaDevices.getUserMedia))`);
    await c.clickSel('.composer [title="Sesli mesaj"]'); await c.until(`document.querySelectorAll('.voice-live span').length > 5`, 'kayıt'); await c.shot('ses-05-kayit-calisma'); await c.clickSel('[title="Kaydı sil"]');
    await c.waitFor('.composer textarea'); await c.until(`window.streams.length === 1 && window.streams[0].getTracks().every(t => t.readyState === 'ended')`, 'mikrofon kapandı'); await sleep(300); await players(c, 2); }, c);
  await step('Mikrofon yoksa açıklama gösterir', async () => {
    await c.js(`void (navigator.mediaDevices.getUserMedia = async () => { throw new DOMException('', 'NotAllowedError'); })`);
    await c.clickSel('.composer [title="Sesli mesaj"]'); await c.waitText('Mikrofon izni verilmedi'); await c.shot('ses-06-izin'); await c.key('Escape', 'Escape', 27); await c.waitFor('.composer textarea'); }, c);
  await step('Liste özeti, dosyalar sekmesi, dar ekran', async () => {
    await b.waitText('🎤 Sesli mesaj (0:0');
    await a.clickSel('.header-tools [title="Mesajlarda ara"]'); await a.js(`void [...document.querySelectorAll('.side-drawer [role=tab]')].find(e => e.textContent === 'Dosyalar').click()`); await a.until(`document.querySelectorAll('.file-row').length === 2`, 'iki ses'); await a.shot('ses-07-dosyalar');
    await b.c.cmd('Emulation.setDeviceMetricsOverride', { width: 400, height: 800, deviceScaleFactor: 1, mobile: false }); await b.goto(room); await players(b, 2); await sleep(300); await b.shot('ses-08-dar'); }, b);
  for (const p of [a, b, c]) if (p.logs.length) fail(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
