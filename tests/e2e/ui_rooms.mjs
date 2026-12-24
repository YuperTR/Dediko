// Sesli kanal ve grup odası: gerçek WebRTC, sahte kamera ve mikrofonla. A Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT, { audio: 'fixtures/konusma.wav' });
const ua = await user('roa'), ub = await user('rob'), uc = await user('roc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
for (const [x, y] of [[ua, ub], [ua, uc], [ub, uc]]) { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); }
const srv = (await ua.call('POST', '/servers', { name: 'Oyun Gecesi' })).body;
const voice = (await ua.call('POST', `/servers/${srv.id}/channels`, { name: 'Lobi', kind: 'voice' })).body.id;
const { code } = (await ua.call('POST', `/servers/${srv.id}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const group = (await ua.call('POST', '/groups', { name: 'Üçlü', user_ids: [ub.id, uc.id] })).body.id;
await ua.call('POST', `/channels/${group}/messages`, { content: 'Akşam konuşalım mı?' });

const open = async (name, u, url, wait) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true });
  await p.goto(url); await p.waitFor(wait); return p;
};
const room = `${APP}/servers/${srv.id}/channels/${voice}`;
const tiles = (p, n) => p.until(`document.querySelectorAll('.voice-tile').length === ${n}`, `${n} kişilik oda`, 15000);
// Bütün eşlerle bağlantı kuruldu ve karşıdan ses geliyor.
const connected = (p, n) => p.until(`(() => { const r = window.__dedikoRoom; if (!r || r.peers.size !== ${n}) return false;
  return [...r.peers.values()].every(x => x.pc.connectionState === 'connected' && x.audio.srcObject?.getAudioTracks()[0]?.readyState === 'live'); })()`, `${n} kişiyle bağlantı`, 25000);
const tileOf = (p, name) => `[...document.querySelectorAll('.voice-tile')].find(t => t.querySelector('.voice-label').textContent.includes(${JSON.stringify(name)}))`;
const playing = (p, name, kind) => p.until(`(() => { const t = ${tileOf(p, name)}; const v = t && t.querySelector('${kind}'); return v && v.videoWidth > 2 && v.currentTime > 0; })()`, `${name} ${kind}`, 20000);

let a, b, c;
try {
  a = await open('A', ua, room, '.voice-stage'); b = await open('B', ub, room, '.voice-stage'); c = await open('C', uc, `${APP}/servers/${srv.id}`, '.sidebar, .rail');
  await step('Boş oda: katıl düğmesi; A girer, alt çubuk çıkar', async () => {
    await a.waitText('Odada kimse yok'); await a.shot('oda-01-bos-sunucu');
    await a.click('Odaya katıl', '.voice-join button'); await a.waitFor('.voice-bar'); await tiles(a, 1); await a.waitText('Ayla (sen)');
    await b.until(`document.querySelectorAll('.voice-tile').length === 1`, 'B, A’yı görür');
    await c.until(`[...document.querySelectorAll('.voice-member')].some(m => m.textContent.includes('Ayla'))`, 'C kenar çubuğunda görür'); }, a);
  await step('B (Sohbet düzeni) girer; ses iki yöne akar, konuşan işaretlenir', async () => {
    await b.click('Odaya katıl', '.voice-join button'); await tiles(a, 2); await tiles(b, 2);
    await connected(a, 1); await connected(b, 1);
    // Sahte mikrofon bip sesi çalar: konuşan kutunun çerçevesi yeşil olur.
    await a.until(`${tileOf(a, 'Bora')}?.classList.contains('speaking')`, 'Bora konuşuyor görünür', 20000);
    await a.shot('oda-02-iki-kisi-sunucu'); await b.shot('oda-02-iki-kisi-sohbet'); }, b);
  await step('Mikrofon kapanınca diğerleri görür', async () => {
    await b.clickSel('.voice-bar [title="Mikrofonu kapat"]'); await a.until(`${tileOf(a, 'Bora')}?.querySelector('.voice-label .icon')`, 'kapalı mikrofon işareti');
    await b.until(`!window.__dedikoRoom.live()`, 'ses gitmez');
    await b.clickSel('.voice-bar [title="Mikrofonu aç"]'); await a.until(`!${tileOf(a, 'Bora')}?.querySelector('.voice-label .icon')`, 'mikrofon açıldı'); }, b);
  await step('B kamerasını açar, A görür', async () => {
    await b.clickSel('.voice-bar [title="Kamerayı aç"]'); await playing(a, 'Bora', 'video.voice-video'); await playing(b, 'Bora', 'video.voice-video');
    await b.until(`(() => { const v = document.querySelector('video.voice-video.mirror'); return v.muted && v.srcObject.getAudioTracks().length === 0; })()`, 'kendi önizlemesinde ses yok');
    await a.shot('oda-03-kamera-sunucu'); }, a);
  await step('A ekranını paylaşır; B görür, kenar çubuğunda CANLI yazar', async () => {
    await a.tap('.voice-bar [title="Ekranı paylaş"]'); await playing(b, 'Ayla', 'video.voice-screen');
    await c.until(`[...document.querySelectorAll('.voice-member')].some(m => m.textContent.includes('Ayla') && m.textContent.includes('CANLI'))`, 'CANLI işareti');
    await sleep(500); await b.shot('oda-04-ekran-sohbet'); await c.shot('oda-04-kenar-calisma'); }, b);
  await step('C (Çalışma alanı) girer: üç kişi birbirine bağlanır', async () => {
    await c.goto(room); await c.click('Odaya katıl', '.voice-join button');
    for (const p of [a, b, c]) { await tiles(p, 3); await connected(p, 2); }
    await playing(c, 'Bora', 'video.voice-video'); await playing(c, 'Ayla', 'video.voice-screen'); await c.shot('oda-05-uc-kisi-calisma'); }, c);
  await step('Bas-konuş: V basılıyken ses gider', async () => {
    await b.clickSel('.voice-bar .ptt'); await b.until(`!window.__dedikoRoom.live()`, 'bas-konuş açıkken susar');
    await b.c.cmd('Page.bringToFront'); await b.js(`document.activeElement?.blur()`);
    await b.c.cmd('Input.dispatchKeyEvent', { type: 'keyDown', key: 'v', code: 'KeyV', windowsVirtualKeyCode: 86, text: 'v' });
    await b.until(`window.__dedikoRoom.live()`, 'V basılıyken konuşur'); await b.waitText('Konuşuyor'); await b.shot('oda-06-bas-konus');
    await b.c.cmd('Input.dispatchKeyEvent', { type: 'keyUp', key: 'v', code: 'KeyV', windowsVirtualKeyCode: 86 });
    await b.until(`!window.__dedikoRoom.live()`, 'bırakınca susar');
    await b.clickSel('.voice-bar .ptt'); await b.until(`window.__dedikoRoom.live()`, 'bas-konuş kapanınca açık'); }, b);
  await step('Cem kulaklığını kapatır: kimseyi duymaz, mikrofonu kapanır; açınca geri gelir', async () => {
    await c.clickSel('.voice-bar [title="Kulaklığı kapat"]');
    await c.until(`[...window.__dedikoRoom.peers.values()].every(p => p.audio.muted) && !window.__dedikoRoom.live()`, 'Cem duymaz ve konuşmaz');
    await a.until(`${tileOf(a, 'Cem')}?.querySelector('.deafened')`, 'Ayla kulaklık işaretini görür');
    await b.until(`[...document.querySelectorAll('.voice-member')].some(m => m.textContent.includes('Cem') && m.querySelector('[title="Kulaklığı kapalı"]'))`, 'kenar çubuğunda da görünür');
    await c.shot('oda-11-kulaklik-calisma'); await a.shot('oda-11-kulaklik-sunucu');
    await c.clickSel('.voice-bar [title="Kulaklığı aç"]');
    await c.until(`[...window.__dedikoRoom.peers.values()].every(p => !p.audio.muted) && window.__dedikoRoom.live()`, 'Cem yine duyar ve konuşur');
    await a.until(`!${tileOf(a, 'Cem')}?.querySelector('.deafened')`, 'işaret kalkar'); }, c);
  await step('A, Bora\'nın sesini kısar (yalnız kendi bilgisayarında)', async () => {
    await a.js(`(() => { const t = ${tileOf(a, 'Bora')}; t.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
      const r = t.querySelector('.voice-volume input'); r.value = '30'; r.dispatchEvent(new Event('input', { bubbles: true })); })()`);
    await a.until(`localStorage.getItem('dediko-vol-${ub.id}') === '0.3'`, 'ses ayarı saklanır');
    await a.until(`[...window.__dedikoRoom.peers.values()].filter(p => Math.abs(p.audio.volume - 0.3) < 0.01).length === 1`, 'yalnız Bora kısılır');
    await a.shot('oda-09-ses-seviyesi'); }, a);
  await step('Sahip Cem\'i odada susturur; Cem mikrofonunu açamaz', async () => {
    await a.js(`${tileOf(a, 'Cem')}.querySelector('[title="Odada sustur"]').click()`);
    await c.until(`document.querySelector('.voice-bar [title="Yetkili seni odada susturdu"]')?.disabled`, 'Cem\'in düğmesi kilitlenir');
    await c.until(`!window.__dedikoRoom.live()`, 'Cem\'in sesi gitmez');
    await b.until(`${tileOf(b, 'Cem')}?.querySelector('.silenced')`, 'Bora susturulduğunu görür');
    await c.shot('oda-10-susturuldu-calisma'); await b.shot('oda-10-susturuldu-sohbet');
    await a.js(`${tileOf(a, 'Cem')}.querySelector('[title="Susturmayı kaldır"]').click()`);
    await c.clickSel('.voice-bar [title="Mikrofonu aç"]'); await c.until(`window.__dedikoRoom.live()`, 'susturma kalkınca konuşur'); }, c);
  await step('Sahip Bora\'yı odadan çıkarır; Bora tekrar girer', async () => {
    await a.js(`${tileOf(a, 'Bora')}.querySelector('[title="Odadan çıkar"]').click()`);
    await b.until(`!document.querySelector('.voice-bar')`, 'Bora\'nın alt çubuğu kapanır');
    await tiles(a, 2); await tiles(c, 2);
    await b.click('Odaya katıl', '.voice-join button'); for (const p of [a, b, c]) { await tiles(p, 3); await connected(p, 2); } }, b);
  await step('Düz üye Bora\'da yetkili düğmeleri yok', async () => {
    await b.until(`document.querySelectorAll('.voice-volume').length === 2 && !document.querySelector('[title="Odada sustur"]')`, 'yalnız ses ayarı'); }, b);
  await step('Oda değiştirmeden gezinilir; A çıkınca diğerleri görür', async () => {
    await a.clickSel(`.channel-sidebar a[href$="/channels/${srv.channels[0].id}"]`); await a.waitFor('.composer textarea'); await a.waitFor('.voice-bar'); await sleep(1000); await connected(a, 2);
    await a.shot('oda-08-gezinirken-sunucu');
    await a.clickSel('.voice-bar [title="Odadan çık"]'); await a.until(`!document.querySelector('.voice-bar')`, 'alt çubuk kapanır');
    await tiles(b, 2); await tiles(c, 2); await connected(b, 1); }, a);
  await step('Sayfası yenilenen odadan çıkar', async () => {
    await c.goto(room); await tiles(b, 1); }, b);
  await step('Grup sohbetinde oda: A başlatır, B sayıyı görür ve katılır', async () => {
    await b.clickSel('.voice-bar [title="Odadan çık"]');
    await a.goto(`${APP}/dm/${group}`); await a.waitFor('.message'); await b.goto(`${APP}/dm/${group}`); await b.waitFor('.message');
    await a.clickSel('.group-voice'); await a.waitFor('.voice-stage.compact .voice-tile');
    await b.until(`document.querySelector('.group-voice .voice-count')?.textContent === '1'`, 'B sayıyı görür');
    await b.click('Odaya katıl', '.voice-join button'); await connected(a, 1); await connected(b, 1);
    await a.shot('oda-07-grup-sunucu'); await b.shot('oda-07-grup-sohbet');
    await a.clickSel('.group-voice'); await b.until(`document.querySelectorAll('.voice-tile').length === 1`, 'A çıktı'); }, b);
  for (const p of [a, b, c]) if (p.logs.some(l => l.startsWith('EXC'))) throw new Error(`[${p.name}] hata: ${p.logs.join(' | ')}`);
  console.log('\nHepsi geçti');
} catch (e) {
  for (const p of [a, b, c].filter(Boolean)) if (p.logs.length) console.log(p.name, p.logs.slice(-5).join(' | '));
  process.exitCode = 1;
} finally { env.proc.kill(); }
