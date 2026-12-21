// Yanıt dizileri: yan panelde konuşma, canlı güncelleme, iki yazma kutusu, silinen kök, okunmamış, bildirim, takip, dizi listesi, yazıyor. A Sunucu, B Sohbet, C Çalışma alanı düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080', q = JSON.stringify;
const env = await launch(OUT);
const ua = await user('uda'), ub = await user('udb'), uc = await user('udc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout, show_typing: true });
}
const srv = (await ua.call('POST', '/servers', { name: 'Dizi Testi' })).body, ch = srv.channels[0].id;
const { code } = (await ua.call('POST', `/servers/${srv.id}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const send = async (u, content, extra = {}, where = ch) => (await u.call('POST', `/channels/${where}/messages`, { content, ...extra })).body;
const root = await send(ua, 'Sunumu kim hazırlıyor?'); await send(ub, 'Bugün hava güzel');
const dm = (await ua.call('POST', '/conversations', { user_id: ub.id })).body.id; const droot = await send(ua, 'Akşam müsait misin?', {}, dm);
const room = `${APP}/servers/${srv.id}/channels/${ch}`;
const open = async (name, u) => { const p = await newPage(env, name); const [k, v] = u.cookie.split('='); await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true }); await p.goto(room); await p.waitText('Bugün hava güzel'); return p; };
const FAKE = `window.shown = []; window.Notification = class { constructor(t, o) { this.title = t; this.body = o.body; window.shown.push(this); } close() {} static permission = 'granted'; static async requestPermission() { return 'granted'; } }; localStorage.setItem('dediko-notify', 'on');`;
const fail = m => { throw new Error(m); };
const badge = (p, n) => p.until(`(document.querySelector('.threads-button .badge')?.textContent.match(/\\d+/)?.[0] ?? '0') === '${n}'`, `dizi düğmesinde ${n}`);
const enter = p => p.key('Enter', 'Enter', 13);
const PANE = '.thread-pane', MAIN = `#chat-${ch}`;
const reply = async (p, text) => { await p.type(`${PANE} .composer textarea`, text); await enter(p); };
const has = (p, scope, text) => p.until(`[...document.querySelectorAll(${q(scope + ' .message:not(.pending)')})].some(m => m.textContent.includes(${q(text)}))`, `${scope}: ${text}`);
const hasNot = (p, scope, text) => p.until(`![...document.querySelectorAll(${q(scope + ' .message')})].some(m => m.textContent.includes(${q(text)}))`, `${scope} içinde olmamalı: ${text}`);
const act = (p, scope, text, title) => p.until(`(() => { const m = [...document.querySelectorAll(${q(scope + ' .message:not(.pending)')})].find(m => m.textContent.includes(${q(text)})); const b = m?.querySelector('.message-actions [title=${q(title)}]'); b?.click(); return !!b; })()`, `${title}: ${text}`);
const count = (p, n) => p.until(`document.querySelector(${q(MAIN + ' .thread-link strong')})?.textContent === ${q(n + ' yanıt')}`, `${n} yanıt`);

let a, b, c;
try {
  [a, b, c] = await Promise.all([open('A', ua), open('B', ub), open('C', uc)]);
  await step('A dizi başlatır; yanıt sadece dizide, sayı kanalda herkeste görünür', async () => {
    await act(a, MAIN, 'Sunumu kim', 'Dizide yanıtla'); await has(a, PANE, 'Sunumu kim'); await a.waitText('Henüz yanıt yok');
    await reply(a, 'Ben başlıyorum'); await has(a, PANE, 'Ben başlıyorum'); await count(a, 1); await count(b, 1); await count(c, 1);
    await hasNot(a, MAIN, 'Ben başlıyorum'); await hasNot(b, MAIN, 'Ben başlıyorum'); }, a);
  await step('B ve C diziyi açar; konuşma canlı akar', async () => {
    for (const p of [b, c]) { await p.clickSel(`${MAIN} .thread-link`); await has(p, PANE, 'Ben başlıyorum'); }
    await reply(b, 'Görselleri **ben** yaparım'); await has(a, PANE, 'Görselleri ben'); await has(c, PANE, 'Görselleri ben');
    await reply(c, 'Tamam o zaman'); await has(b, PANE, 'Tamam o zaman'); for (const p of [a, b, c]) await count(p, 3);
    await sleep(300); await a.shot('dizi-01-sunucu'); await b.shot('dizi-01-sohbet'); await c.shot('dizi-01-calisma'); }, c);
  await step('İki yazma kutusu birbirine karışmaz: yanıt, emoji, düzenleme, tepki', async () => {
    await act(a, PANE, 'Görselleri ben', 'Yanıtla'); await a.until(`document.activeElement === document.querySelector('${PANE} .composer textarea') && !document.querySelector('${MAIN} .composer-reply')`, 'odak dizide');
    await a.type(`${PANE} .composer textarea`, 'süper '); await a.clickSel(`${PANE} [title="Emoji ekle"]`); await a.waitFor('.emoji-picker'); await a.clickSel('.emoji-picker [role=gridcell], .emoji-picker .emoji-grid button, .emoji-picker button:not(.icon-button)');
    await a.until(`document.querySelector('${PANE} .composer textarea').value.length > 6 && document.querySelector('${MAIN} .composer textarea').value === '' && document.activeElement === document.querySelector('${PANE} .composer textarea')`, 'emoji dizideki kutuya');
    await enter(a); await has(b, PANE, 'süper'); await b.waitFor(`${PANE} .reply-quote`);
    await a.type(`${MAIN} .composer textarea`, 'kanala yazdım'); await a.js(`document.querySelector('${MAIN} .composer textarea').focus()`); await enter(a); await has(b, MAIN, 'kanala yazdım'); await hasNot(b, PANE, 'kanala yazdım');
    await act(a, PANE, 'Ben başlıyorum', 'Düzenle'); await a.type(`${PANE} .edit-box textarea`, 'Ben bitirdim'); await a.js(`document.querySelector('${PANE} .edit-box textarea').focus()`); await enter(a); await has(c, PANE, 'Ben bitirdim');
    await act(b, PANE, 'Sunumu kim', '👍 tepkisi'); await a.until(`document.querySelectorAll('.reaction').length === 2`, 'kökün tepkisi hem kanalda hem dizide'); }, a);
  await step('Yanıt silinir; kök silinince yeri durur, dizi sürer', async () => {
    await act(c, PANE, 'Tamam o zaman', 'Sil'); await c.click('Sil', '.modal button'); await hasNot(a, PANE, 'Tamam o zaman'); await count(a, 3);
    await act(a, MAIN, 'Sunumu kim', 'Sil'); await a.click('Sil', '.modal button');
    for (const p of [a, b, c]) { await has(p, MAIN, 'Bu mesaj silindi'); await has(p, PANE, 'Bu mesaj silindi'); }
    await reply(b, 'hâlâ buradayız'); await has(a, PANE, 'hâlâ buradayız'); await count(c, 4); await a.shot('dizi-02-silinen-kok'); }, a);
  await step('Aramadaki yanıt dizisini açar ve gösterir; kapatınca panel kalkar', async () => {
    await a.clickSel('[title="Diziyi kapat"]'); await a.until(`!document.querySelector('${PANE}')`, 'panel kapanır');
    await a.clickSel('[title="Mesajlarda ara"]'); await a.type('.drawer-search input[type=search]', 'buradayız'); await a.clickSel('.drawer-body .result'); await a.waitFor(`${PANE} .message.flash`); }, a);
  // Yeni sayfada, yan panel kapalıyken.
  const root2 = await send(ua, 'Prova ne zaman?');
  await step('Dizide "yazıyor" sadece dizide görünür', async () => {
    for (const p of [a, b]) { await p.goto(room); await has(p, MAIN, 'Prova ne zaman?'); }
    await act(a, MAIN, 'Prova ne zaman?', 'Dizide yanıtla'); await has(a, PANE, 'Prova ne zaman?'); await act(b, MAIN, 'Prova ne zaman?', 'Dizide yanıtla'); await b.waitFor(`${PANE} .composer textarea`);
    await b.type(`${PANE} .composer textarea`, 'yaz'); await a.until(`document.querySelector('${PANE} .typing-line').textContent === 'Bora yazıyor...'`, 'dizide yazıyor');
    if (await a.js(`document.querySelector('${MAIN} .typing-line').textContent`) !== '') fail('kanalda da yazıyor göründü');
    await reply(b, 'Perşembe olsun'); await has(a, PANE, 'Perşembe olsun'); await a.until(`document.querySelector('${PANE} .typing-line').textContent === ''`, 'yazıyor kalkar'); await badge(a, 0); }, a);
  await step('Panel kapalıyken gelen yanıt: düğmede, özette ve sekmede sayı; bildirim diziyi açar', async () => {
    await a.clickSel('[title="Diziyi kapat"]'); await a.until(`!document.querySelector('${PANE}')`, 'kapandı'); await a.js(FAKE);
    await reply(b, 'Saat ikide'); await reply(b, 'Salon B'); await badge(a, 2); await badge(b, 0); await badge(c, 0);
    await a.until(`document.querySelector('${MAIN} .thread-link.unread .badge')?.textContent === '2 yeni'`, 'özette 2 yeni'); await a.until(`document.title.startsWith('(')`, 'sekme başlığı');
    const n = await a.js(`({ n: shown.length, t: shown[0]?.title, b: shown[0]?.body })`); if (n.n !== 2 || !n.t.includes('Bora (yanıt dizisi, #') || n.b !== 'Saat ikide') fail('bildirim: ' + q(n));
    await sleep(200); await a.shot('dizi-05-okunmamis');
    await a.goto(`${APP}/friends`); await badge(a, 2); await a.js(FAKE); await reply(b, 'Geç kalmayın'); await badge(a, 3); await a.until(`shown.length === 1`, 'bildirim'); await a.shot('dizi-06-ana-sayfa');
    await a.js(`shown[0].onclick()`); await a.waitFor(`${PANE} .message.flash`); await has(a, PANE, 'Geç kalmayın'); await a.waitFor(`${PANE} .new-separator`); await badge(a, 0); await a.shot('dizi-07-yeni-cizgisi'); }, a);
  await step('Dizi listesi: başka kanaldan açılır; takip bırakılınca sayılmaz, yeniden alınır', async () => {
    await b.clickSel('[title="Diziyi kapat"]'); await c.goto(room); await has(c, MAIN, 'Prova ne zaman?'); await act(c, MAIN, 'Prova ne zaman?', 'Dizide yanıtla'); await c.waitFor(`${PANE} [title="Diziyi takip et"]`);
    await reply(c, 'Ben de gelirim'); await has(c, PANE, 'Ben de gelirim'); await c.waitFor(`${PANE} [title="Takibi bırak"]`); await badge(b, 1);
    await b.goto(APP + "/"); await badge(b, 1); await b.clickSel('.threads-button'); await b.until(`document.querySelectorAll('.drawer-body .result').length >= 2 && document.querySelector('.drawer-body .result').textContent.includes('Prova ne zaman?')`, 'liste'); await b.waitText('1 yeni'); await sleep(200); await b.shot('dizi-08-liste-sohbet');
    await c.clickSel('.threads-button'); await c.waitText('Son yanıt'); await sleep(200); await c.shot('dizi-08-liste-calisma'); await a.clickSel('.header-tools .threads-button'); await a.waitText('Son yanıt'); await sleep(200); await a.shot('dizi-08-liste-sunucu');
    await b.clickSel('.drawer-body .result'); await has(b, PANE, 'Ben de gelirim'); await badge(b, 0);
    await b.clickSel(`${PANE} [title="Takibi bırak"]`); await b.waitFor(`${PANE} [title="Diziyi takip et"]`); await b.clickSel('[title="Diziyi kapat"]'); await send(uc, 'duymasın', { thread: root2.id }); await badge(a, 1); await sleep(300); await badge(b, 0);
    await send(uc, `@${ub.name} bunu duy`, { thread: root2.id }); await badge(b, 1); await b.clickSel(`${MAIN} .thread-link.unread`); await badge(b, 0); await b.clickSel(`${PANE} [title="Diziyi takip et"]`); await b.waitFor(`${PANE} [title="Takibi bırak"]`);
    await b.clickSel('[title="Diziyi kapat"]'); await send(uc, 'artık duysun', { thread: root2.id }); await badge(b, 1); }, b);
  await step('Aramada dizi yanıtının yeri yazar', async () => {
    await c.clickSel('[title="Mesajlarda ara"]'); await c.type('.drawer-search input[type=search]', 'Salon'); await c.until(`document.querySelector('.drawer-body .result small.ellipsis')?.textContent.startsWith('Yanıt dizisi · #')`, 'etiket'); await c.shot('dizi-09-arama'); }, c);
  await step('Birebir sohbette dizi; başka yere geçince gizlenir', async () => {
    await b.goto(`${APP}/dm/${dm}`); await has(b, `#chat-${dm}`, 'Akşam müsait'); await act(b, `#chat-${dm}`, 'Akşam müsait', 'Dizide yanıtla'); await reply(b, 'Evet, 8 gibi'); await has(b, PANE, 'Evet, 8 gibi'); await sleep(200); await b.shot('dizi-03-dm');
    await a.goto(`${APP}/dm/${dm}`); await a.until(`document.querySelector('#chat-${dm} .thread-link strong')?.textContent === '1 yanıt'`, 'DM özeti'); await a.clickSel(`#chat-${dm} .thread-link`); await has(a, PANE, 'Evet, 8 gibi');
    await a.click('Arkadaşlar', 'a'); await a.until(`!document.querySelector('${PANE}')`, 'panel gizlenir'); }, b);
  await step('Dar ekranda panel bütün ekranı kaplar', async () => {
    await b.c.cmd('Emulation.setDeviceMetricsOverride', { width: 400, height: 800, deviceScaleFactor: 1, mobile: false }); await sleep(400); await b.shot('dizi-04-dar');
    await b.until(`(() => { const r = document.querySelector('${PANE}').getBoundingClientRect(); return r.width === 400 && document.documentElement.scrollWidth <= 400; })()`, 'taşma yok'); }, b);
  for (const p of [a, b, c]) if (p.logs.length) throw new Error(`[${p.name}] konsol: ` + p.logs.join(' | '));
  console.log('\nHepsi geçti');
} catch (e) { console.error(e.message); for (const p of [a, b, c]) if (p?.logs.length) console.error(p.name, p.logs.slice(0, 5)); process.exitCode = 1; }
env.proc.kill(); await sleep(300); process.exit();
