// Çalışma alanı düzeni (Slack tarzı), kayıtta düzen seçimi ve düzenler/temalar arasında geçiş.
import { launch, newPage, step, sleep } from './cdp.mjs';
const OUT = process.argv[2]; const APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT); const n = Date.now().toString().slice(-6); const A = 'selin' + n, B = 'onur' + n;
const size = (p, width) => p.c.cmd('Emulation.setDeviceMetricsOverride', { width, height: 800, deviceScaleFactor: 1, mobile: false });
const visible = sel => `(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.getClientRects().length > 0; })()`;
const noOverflow = async (p, where) => { if (await p.js(`document.documentElement.scrollWidth > innerWidth || document.documentElement.scrollHeight > innerHeight`)) throw new Error('taşma var: ' + where); };
try {
  const a = await newPage(env, 'A'), b = await newPage(env, 'B');
  const send = async (p, text) => { await p.type('.composer textarea', text); await p.key('Enter', 'Enter', 13); };
  const register = async (p, user, layout) => {
    await p.goto(APP + '/register'); await p.waitText('Hesap oluştur');
    for (const [i, v] of [user, `${user}@ornek.com`, 'gizli1234', 'gizli1234'].entries()) await p.type('input', v, i);
    if (layout) await p.click(layout, '.layout-picker button'); if (p === a) await p.shot('layout-workspace-00-kayit');
    await p.click('Kayıt ol', 'button'); await p.waitText('Merhaba,'); };
  await step('Kayıtta seçilen düzenle başlanır', async () => {
    await register(a, A, 'Çalışma alanı düzeni'); await a.waitFor('.ui-workspace .rail'); await register(b, B); await b.waitFor('.ui-server .server-rail'); }, a);
  await step('Çalışma alanı oluşturulur, ilk kanal açılır', async () => {
    await a.clickSel('.switcher-button'); await a.click('Çalışma alanı oluştur', '.menu button'); await a.waitText('Çalışma alanı adı');
    if (await a.js(`document.querySelector('.modal input').value`) !== `${A} çalışma alanı`) throw new Error('varsayılan ad yanlış');
    await a.type('.modal input', 'Proje Ekibi'); await a.click('Oluştur', '.modal button'); await a.waitText('#genel kanalına hoş geldin');
    if (await a.js(`/sunucu|topluluk/i.test(document.querySelector('.shell').innerText)`)) throw new Error('yanlış sözcük'); }, a);
  await step('Davet, mesajlaşma ve ayrıntılar paneli', async () => {
    await a.click('Kişi davet et', '.add-row'); await a.waitText('Proje Ekibi çalışma alanına davet et'); await a.until(`document.querySelector('.modal input[readonly]')?.value.includes('/invite/')`, 'bağlantı yok');
    const link = await a.js(`document.querySelector('.modal input[readonly]').value`); await a.clickSel('.modal button[aria-label="Kapat"]');
    await b.goto(link); await b.click('Sunucuya katıl', 'button'); await b.waitFor('.composer textarea'); await send(b, 'Merhaba ekip'); await a.waitText('Merhaba ekip');
    await send(a, 'Hoş geldin!'); await a.waitText('Hoş geldin!'); await send(a, 'Toplantı saat 14:00\'te.'); await b.waitText('Toplantı saat');
    await a.clickSel('.member-stack'); await a.waitText('Çevrimiçi — 2'); await a.click('Hakkında', '.details-tabs button'); await a.waitText('Konu eklenmemiş'); }, a);
  await step('DM açılınca kanallar kenar çubuğunda kalır', async () => {
    await a.click('Üyeler 2', '.details-tabs button'); await a.click(B, '.member'); await a.click('Mesaj gönder', '.modal button'); await a.until(`location.pathname.startsWith('/dm/')`, 'DM açılmadı');
    await a.waitFor('.dm-item.active'); await a.waitFor('.channel-item'); await send(a, 'Özelden yazıyorum'); await a.waitFor('.message:not(.pending) .message-content'); await a.shot('layout-workspace-01-dm'); }, a);
  await step('DM\'deyken kanal oluşturulur', async () => {
    await a.click('Kanal ekle', '.add-row'); await a.type('.modal input[placeholder="yeni-kanal"]', 'tasarim'); await a.click('Oluştur', '.modal button'); await a.waitText('#tasarim kanalına');
    await a.click('genel', '.channel-item a'); await a.waitText('Merhaba ekip'); await a.clickSel('.header-person'); await a.waitFor('.details-pane'); await a.shot('layout-workspace-02-kanal'); }, a);
  await step('Bölümler katlanır', async () => {
    const before = await a.js(`document.querySelectorAll('.dm-item').length`); if (before !== 1) throw new Error('DM sayısı: ' + before);
    await a.clickSel('.dm-section .category-toggle'); await a.until(`!document.querySelector('.dm-item')`, 'katlanmadı'); await a.clickSel('.dm-section .category-toggle'); await a.waitFor('.dm-item'); }, a);
  await step('Durum menüsü', async () => { await a.clickSel('.user-panel-main'); await a.waitFor('.user-panel .menu'); await a.shot('layout-workspace-03-durum'); await a.click('Boşta', '.user-panel .menu button'); await a.waitFor('.user-panel-main .presence-idle'); }, a);
  await step('Ayarlar penceresi ve çalışma alanı ayarları', async () => {
    await a.clickSel('a[title="Ayarlar"]'); await a.waitFor('.settings-window'); await a.click('Görünüm', '.settings-nav button'); await a.waitText('Arayüz düzeni'); await a.shot('layout-workspace-04-ayarlar');
    await a.key('Escape', 'Escape', 27); await a.waitFor('.composer'); await a.serverMenu('Çalışma alanı ayarları'); await a.waitText('Çalışma alanını sil'); await a.clickSel('.settings-close'); await a.waitFor('.composer'); }, a);
  await step('Dar ekran: liste → kanal → geri', async () => {
    await a.clickSel('.details-pane button[title="Kapat"]').catch(() => {}); await size(a, 420); await a.until(`${visible('.composer')} && !${visible('.channel-sidebar')} && !${visible('.rail')}`, 'tek panel değil'); await noOverflow(a, 'kanal');
    await a.shot('layout-workspace-05-dar-kanal'); await a.clickSel('.channel-header .back-link'); await a.until(`${visible('.channel-sidebar')} && ${visible('.rail')}`, 'listeye dönmedi'); await noOverflow(a, 'liste'); await a.shot('layout-workspace-06-dar-liste');
    await a.click('Kişiler', '.rail-link'); await a.until(visible('.friends-header .back-link'), 'kişilerden dönülemiyor'); await noOverflow(a, 'kişiler'); await a.clickSel('.friends-header .back-link'); await a.until(visible('.channel-sidebar'), 'geri dönmedi');
    await a.clickSel('a[title="Ayarlar"]'); await a.waitFor('.settings-window'); await noOverflow(a, 'ayarlar'); await a.shot('layout-workspace-07-dar-ayarlar'); await a.clickSel('.settings-close'); await size(a, 1280); }, a);
  await step('Üç düzen, iki tema: aynı kanalda kalınır, mesajlar aynı', async () => {
    await a.click('genel', '.channel-item a'); await a.waitText('Merhaba ekip'); const url = await a.url();
    for (const [layout, ui] of [['Sunucu düzeni', 'server'], ['Sohbet düzeni', 'chat'], ['Çalışma alanı düzeni', 'workspace']]) for (const [theme, cls] of [['Açık', 'light'], ['Koyu', 'dark']]) {
      await a.clickSel('a[title="Ayarlar"]'); await a.click('Görünüm', '.settings-nav button'); await a.click(layout, '.choice'); await a.waitFor('.ui-' + ui); await a.click(theme, '.segmented button'); await a.waitFor('.theme-' + cls);
      await a.clickSel('.settings-close'); await a.until(`location.pathname === ${JSON.stringify(url)}`, 'başka sayfaya gitti'); await a.waitText('Merhaba ekip'); await a.waitText('Toplantı saat'); await noOverflow(a, ui);
      await a.shot(`gecis-${ui}-${cls}`); } }, a);
  await step('Yavaş bağlantıda yüklenirken başka kanala geçip dönünce kanal yine açılır', async () => {
    const net = latency => a.c.cmd('Network.emulateNetworkConditions', { offline: false, latency, downloadThroughput: -1, uploadThroughput: -1 });
    await a.c.cmd('Network.enable'); await a.goto(APP + '/friends'); await a.waitFor('.channel-item a'); await sleep(500); await net(700);
    await a.click('genel', '.channel-item a'); await a.waitText('Mesajlar yükleniyor'); await a.click('tasarim', '.channel-item a'); await sleep(100); await a.click('genel', '.channel-item a'); await a.waitText('Merhaba ekip');
    await send(a, 'Gönderip hemen ayrıldım'); await a.click('tasarim', '.channel-item a'); await sleep(1800); await a.click('genel', '.channel-item a'); await a.waitText('Gönderip hemen ayrıldım');
    await a.until(`!document.querySelector('.message.pending')`, 'mesaj gönderiliyor durumunda kaldı'); await net(0); }, a);
  await step('Çalışma alanı silinince kenar çubuğu boş kalır', async () => {
    await a.serverMenu('Çalışma alanı ayarları'); await a.click('Çalışma alanını sil', '.settings-nav button'); await a.type('.danger-zone input', 'Proje Ekibi'); await a.click('kalıcı olarak sil', '.danger-zone button');
    await a.waitText('Henüz bir çalışma alanında değilsin'); await a.until(`!document.querySelector('.channel-item')`, 'kanal kaldı'); }, a);
  for (const p of [a, b]) if (p.logs.length) { console.log(p.name, 'konsol:', p.logs.slice(0, 8)); process.exitCode = 1; }
} finally { env.proc.kill(); }
