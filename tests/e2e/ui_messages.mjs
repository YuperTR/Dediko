// Mesaj özellikleri: Markdown, yanıt, düzenleme, silme, tepki, anma, dosya ve okunmamış sayaçları.
// A Sunucu, B Sohbet, C Çalışma alanı düzeninde; hepsi aynı kanalda.
import { writeFileSync } from 'node:fs';
import { launch, newPage, sleep, step } from './cdp.mjs';
import { API, PNG, user } from './api.mjs';
const OUT = process.argv[2], APP = 'http://localhost:8080';
const env = await launch(OUT);
const fail = m => { throw new Error(m); };

const ua = await user('mesa'), ub = await user('mesb'), uc = await user('mesc');
for (const [u, name, layout] of [[ua, 'Ayla', 'server'], [ub, 'Bora', 'chat'], [uc, 'Cem', 'workspace']]) {
  await u.call('PATCH', '/users/me', { display_name: name }); await u.call('PATCH', '/users/me/settings', { layout });
}
const srv = (await ua.call('POST', '/servers', { name: 'Mesaj Testi' })).body;
const { code } = (await ua.call('POST', `/servers/${srv.id}/invites`, {})).body;
for (const u of [ub, uc]) await u.call('POST', `/invites/${code}/accept`);
const ch = srv.channels[0].id, other = (await ua.call('POST', `/servers/${srv.id}/channels`, { name: 'diger', kind: 'text' })).body.id;
const dm = (await ua.call('POST', '/conversations', { user_id: ub.id })).body.id;
const room = `${APP}/servers/${srv.id}/channels/${ch}`;

const open = async (name, u, url) => {
  const p = await newPage(env, name); const [k, v] = u.cookie.split('=');
  await p.c.cmd('Network.setCookie', { name: k, value: v, url: 'http://localhost:3000', httpOnly: true });
  await p.goto(url); await p.waitFor('.composer textarea'); return p;
};
const enter = async p => { for (const type of ['keyDown', 'keyUp']) await p.c.cmd('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 }); };
const say = async (p, text) => { await p.type('.composer textarea', text); await enter(p); };
// Metni içeren mesajda bir işlem düğmesine basar.
const act = (p, text, title) => p.until(`(() => { const m = [...document.querySelectorAll('.message:not(.pending)')].find(m => m.textContent.includes(${JSON.stringify(text)})); const b = m?.querySelector('.message-actions [title="${title}"]'); b?.click(); return !!b; })()`, `işlem yok: ${title}`);
const msg = text => `[...document.querySelectorAll('.message')].find(m => m.textContent.includes(${JSON.stringify(text)}))`;

let a, b, c;
try {
  a = await open('A', ua, room); b = await open('B', ub, room); c = await open('C', uc, room);
  const pages = [a, b, c];
  await step('Markdown üç düzende de biçimlenir, HTML çalışmaz', async () => {
    await say(a, '**kalın** *italik* ~~çizili~~ `kod` https://ornek.com <img src=x onerror="document.title=1">');
    await say(a, '```rust\nfn main() {}\n```\n> alıntı satırı');
    for (const p of pages) {
      await p.waitText('alıntı satırı');
      const tags = await p.js(`['strong','em','s','code','pre','blockquote','a[target=_blank]'].filter(t => !document.querySelector('.message-content ' + t)).join()`);
      if (tags) fail('eksik: ' + tags);
      if (await p.js(`!!document.querySelector('.message-content img')`)) fail('HTML çalıştı');
    } }, a);
  await step('Spoiler tıklanınca açılır', async () => {
    await say(b, 'filmin sonu: ||katil uşak||'); await a.waitText('katil uşak');
    if (await a.js(`getComputedStyle(document.querySelector('.spoiler > span')).visibility`) !== 'hidden') fail('kapalı değil');
    await a.clickSel('.spoiler'); await a.until(`getComputedStyle(document.querySelector('.spoiler > span')).visibility === 'visible'`, 'açılmadı'); }, a);
  await step('Yanıt alıntıyla gider, alıntıya tıklayınca mesaj vurgulanır', async () => {
    await act(b, 'kalın', 'Yanıtla'); await b.waitFor('.composer-reply'); await say(b, 'buna katılıyorum');
    for (const p of pages) { await p.waitFor('.reply-quote'); if (!await p.js(`document.querySelector('.reply-quote').textContent.includes('Ayla')`)) fail('yazar yok'); }
    if (await b.js(`!!document.querySelector('.composer-reply')`)) fail('yanıt çubuğu kapanmadı');
    await c.clickSel('.reply-quote'); await c.waitFor('.message.flash'); }, b);
  await step('Düzenleme herkeste görünür', async () => {
    await act(b, 'buna katılıyorum', 'Düzenle'); await b.waitFor('.edit-box textarea');
    await b.type('.edit-box textarea', 'buna kesinlikle katılıyorum'); await b.js(`document.querySelector('.edit-box textarea').focus()`); await enter(b);
    for (const p of pages) { await p.waitText('kesinlikle'); await p.waitText('(düzenlendi)'); }
    await b.until(`!document.querySelector('.edit-box')`, 'kutu kapanmadı'); }, b);
  await step('Boş kutuda yukarı ok son mesajı düzenler, Esc vazgeçer', async () => {
    await b.js(`document.querySelector('.composer textarea').focus()`); await b.key('ArrowUp', 'ArrowUp', 38);
    await b.waitFor('.edit-box textarea'); await b.key('Escape', 'Escape', 27); await b.until(`!document.querySelector('.edit-box')`, 'Esc kapatmadı'); }, b);
  await step('Tepki verilir, sayılır ve geri alınır', async () => {
    await act(a, 'kesinlikle', '👍 tepkisi'); await b.waitFor('.reaction');
    await b.clickSel('.reaction'); await a.until(`document.querySelector('.reaction').innerText.replace(/\\s/g, '').endsWith('2')`, 'sayı 2 olmadı');
    await act(c, 'kesinlikle', 'Tepki ekle'); await c.waitFor('.emoji-picker'); await c.shot('mesaj-01-emoji');
    await c.click('🔥', '.emoji-picker button'); await a.until(`document.querySelectorAll('.reaction').length === 2`, 'ikinci tepki gelmedi');
    await b.clickSel('.reaction'); await a.until(`document.querySelector('.reaction').innerText.replace(/\\s/g, '').endsWith('1')`, 'geri alınmadı'); }, a);
  await step('@ yazınca kişiler önerilir, seçilen kişi anılır', async () => {
    await a.type('.composer textarea', 'bak @ce'); await a.waitFor('.mention-list'); await a.waitText('@' + uc.name); await a.shot('mesaj-02-anma');
    await enter(a); await a.until(`document.querySelector('.composer textarea').value === 'bak @${uc.name} '`, 'ad yazılmadı');
    if (await a.js(`${msg('bak @')} !== undefined`)) fail('Enter öneriyi seçerken gönderdi');
    await enter(a); await c.waitFor('.message.mentioned .mention.me'); await b.waitText('@Cem');
    if (await b.js(`!!document.querySelector('.message.mentioned')`)) fail('B anılmadı ama vurgulandı'); }, a);
  await step('Dosya seçilir, yüklenir, mesajla gider; resim büyütülür', async () => {
    writeFileSync(`${OUT}/kedi.png`, PNG); writeFileSync(`${OUT}/ödev notları.txt`, 'merhaba');
    const root = (await a.c.cmd('DOM.getDocument')).result.root.nodeId;
    const input = (await a.c.cmd('DOM.querySelector', { nodeId: root, selector: '.attach-button input' })).result.nodeId;
    await a.c.cmd('DOM.setFileInputFiles', { nodeId: input, files: [`${OUT}/kedi.png`, `${OUT}/ödev notları.txt`] });
    await a.waitText('7 bayt'); await a.until(`document.querySelectorAll('.upload').length === 2 && !document.body.textContent.includes('Yükleniyor')`, 'yüklenmedi');
    await a.js(`document.querySelector('.composer textarea').focus()`); await enter(a);
    for (const p of pages) { await p.waitFor('.attachment-file'); await p.until(`document.querySelector('.attachment-image img')?.naturalWidth === 1`, 'resim yüklenmedi'); await p.waitText('ödev notları.txt'); }
    await b.clickSel('.attachment-image'); await b.waitFor('.lightbox'); await b.key('Escape', 'Escape', 27); await b.until(`!document.querySelector('.lightbox')`, 'kapanmadı'); }, a);
  await step('Sürükleyip bırakılan dosya eklenir', async () => {
    const drag = (type, sel) => c.js(`(() => { const d = new DataTransfer(); d.items.add(new File(['x'.repeat(2000)], 'suruklenen.csv', { type: 'text/csv' }));
      document.querySelector('${sel}').dispatchEvent(new DragEvent('${type}', { bubbles: true, cancelable: true, dataTransfer: d })); })()`);
    await drag('dragenter', '.chat'); await c.waitFor('.drop-zone'); await drag('drop', '.drop-zone');
    await c.waitText('suruklenen.csv'); await c.waitText('2 KB'); if (await c.js(`!!document.querySelector('.drop-zone')`)) fail('alan kapanmadı');
    await c.clickSel('[title="Dosyayı çıkar"]'); await c.waitGone('suruklenen.csv'); }, c);
  await step('Okunamayan dosya takılı kalmaz, hata gösterir', async () => {
    const root = (await c.c.cmd('DOM.getDocument')).result.root.nodeId;
    const nodeId = (await c.c.cmd('DOM.querySelector', { nodeId: root, selector: '.attach-button input' })).result.nodeId;
    await c.c.cmd('DOM.setFileInputFiles', { nodeId, files: [`${OUT}/olmayan-dosya.txt`] });
    await c.waitText('Dosya okunamadı'); await c.clickSel('[title="Dosyayı çıkar"]'); }, c);
  await step('Sunucu sahibi başkasının mesajını siler; onay sorulur', async () => {
    if (await b.js(`!!${msg('kalın')}.querySelector('[title="Sil"]')`)) fail('B başkasının mesajını silebiliyor');
    await say(b, 'silinecek mesaj'); await a.waitText('silinecek mesaj'); await act(a, 'silinecek mesaj', 'Sil'); await a.click('Sil', '.modal button');
    for (const p of pages) await p.waitGone('silinecek mesaj'); }, a);
  for (const [p, f] of [[a, 'sunucu'], [b, 'sohbet'], [c, 'calisma']]) await p.shot(`mesaj-03-${f}`);

  await step('Okunmamış sayaçları üç düzende görünür, açınca sıfırlanır', async () => {
    for (const p of pages) { await p.click('diger', '.channel-item a'); await p.until(`location.pathname.endsWith('${other}')`, 'kanal açılmadı'); await p.waitText('kanalının başlangıcı'); }
    await ua.call('POST', `/channels/${ch}/messages`, { content: 'kaçırdığın mesaj' });
    await ua.call('POST', `/channels/${ch}/messages`, { content: '@herkes toplantı' });
    for (const p of [b, c]) await p.waitFor('.channel-item .badge');
    if (await b.js(`[...document.querySelectorAll('.channel-item .badge')].map(x => x.innerText.trim()).join()`) !== '1,2') fail('sohbet sayıları');
    if (!await c.js(`!!document.querySelector('.channel-item.unread')`)) fail('çalışma alanında kalın değil');
    if (await a.js(`!!document.querySelector('.channel-item.unread')`)) fail('yazanda okunmamış var');
    await b.until(`document.title === '(1) Dediko'`, 'başlıkta sayı yok');
    await b.shot('mesaj-04-okunmamis-sohbet'); await c.shot('mesaj-04-okunmamis-calisma');
    await c.click('genel', '.channel-item a'); await c.waitText('kaçırdığın mesaj'); await c.waitFor('.new-separator'); await c.shot('mesaj-05-yeni-cizgisi');
    const after = await c.js(`document.querySelector('.new-separator').nextElementSibling.textContent.includes('kaçırdığın')`); if (!after) fail('çizgi yanlış yerde');
    await c.until(`!document.querySelector('.channel-item.unread, .channel-item .badge')`, 'sayaç sıfırlanmadı');
    const left = (await uc.call('GET', '/unread')).body.filter(u => u.channel_id === ch); if (left.length) fail('sunucuda okunmadı'); }, c);
  await step('Açık kanala gelen mesaj okunmuş sayılır; yukarıdayken sayılmaz', async () => {
    await ua.call('POST', `/channels/${ch}/messages`, { content: 'bakarken geldi' }); await c.waitText('bakarken geldi'); await sleep(300);
    if ((await uc.call('GET', '/unread')).body.length) fail('okunmamış kaldı');
    for (let i = 0; i < 30; i++) await ua.call('POST', `/channels/${ch}/messages`, { content: `satır ${i}` });
    await c.waitText('satır 29'); await c.js(`document.querySelector('.message-scroller').scrollTop = -500`); await c.waitFor('.jump-latest');
    await ua.call('POST', `/channels/${ch}/messages`, { content: 'yukarıdayken' }); await c.waitText('1 yeni mesaj'); await c.shot('mesaj-06-yukarida');
    await c.clickSel('.jump-latest'); await c.until(`!document.querySelector('.jump-latest')`, 'düğme kalkmadı'); await sleep(300);
    if ((await uc.call('GET', '/unread')).body.length) fail('inince okunmadı'); }, c);
  await step('DM sayacı ve yarım kalan metin: yazılan, başka kanala taşınmaz', async () => {
    await a.type('.composer textarea', 'yarım kalan'); await ua.call('POST', `/channels/${dm}/messages`, { content: 'DM selam' });
    await ub.call('POST', `/channels/${dm}/messages`, { content: 'DM cevap' });
    await a.waitFor('.rail-badge'); if (await a.js(`document.querySelector('.rail-badge').innerText`) !== '1') fail('DM rozeti');
    await a.click('genel', '.channel-item a'); await a.waitText('satır 29');
    if (await a.js(`document.querySelector('.composer textarea').value`) !== '') fail('metin taşındı');
    await a.goto(`${APP}/dm/${dm}`); await a.waitText('DM cevap'); await a.until(`!document.querySelector('.rail-badge')`, 'DM okunmadı');
    await act(a, 'DM cevap', 'Yanıtla'); await say(a, 'DM yanıt'); await a.waitFor('.reply-quote'); await a.shot('mesaj-07-dm'); }, a);
  await step('Konsolda hata yok', async () => { const logs = pages.flatMap(p => p.logs); if (logs.length) fail(logs.join(' | ')); });
} catch { process.exitCode = 1; } finally { env.proc.kill(); }
process.exit();
