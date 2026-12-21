// Sohbet düzeni (WhatsApp tarzı): liste, balonlar, topluluklar, ayarlar, dar ekran. B, Sunucu düzeninde kalır.
import { launch, newPage, step, sleep } from './cdp.mjs';
const OUT = process.argv[2]; const APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT); const n = Date.now().toString().slice(-6); const A = 'irem' + n, B = 'kaan' + n;
const size = (p, width) => p.c.cmd('Emulation.setDeviceMetricsOverride', { width, height: 800, deviceScaleFactor: 1, mobile: false });
const visible = sel => `(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.getClientRects().length > 0; })()`;
const noOverflow = async p => { if (await p.js(`document.documentElement.scrollWidth > innerWidth || document.documentElement.scrollHeight > innerHeight`)) throw new Error('taşma var'); };
try {
  const a = await newPage(env, 'A'), b = await newPage(env, 'B');
  const send = async (p, text) => { await p.type('.composer textarea', text); await p.key('Enter', 'Enter', 13); };
  for (const [p, user] of [[a, A], [b, B]]) {
    await p.goto(APP + '/register'); await p.waitText('Hesap oluştur');
    for (const [i, v] of [user, `${user}@ornek.com`, 'gizli1234', 'gizli1234'].entries()) await p.type('input', v, i);
    await p.click('Kayıt ol', 'button'); await p.waitText('Merhaba,');
  }
  await step('Ayarlardan Sohbet düzenine geçilir, ekran hemen değişir', async () => {
    await a.clickSel('a[title="Ayarlar"]'); await a.click('Görünüm', '.settings-nav button'); await a.click('Sohbet düzeni', '.choice');
    await a.waitFor('.ui-chat .side-pane .settings-nav'); await a.waitText('Arayüz düzeni'); await a.shot('layout-chat-01-ayarlar');
    await a.key('Escape', 'Escape', 27); await a.waitFor('.bottom-tabs'); }, a);
  await step('Kişi bulunur, yazışma balonlarla görünür', async () => {
    await a.click('Kişiler', '.bottom-tabs a'); await a.waitFor('.side-pane .friends-header'); await a.click('Arkadaş ekle', '[role=tab]');
    await a.type('input[type=search]', B); await a.click(B, '.person-main'); await a.click('Mesaj gönder', '.modal button'); await a.waitFor('.composer textarea');
    await send(a, 'Selam!'); await a.until(`document.querySelector('.message.mine:not(.pending) .bubble-meta time')`, 'balon yok'); await send(a, 'Bu ikinci mesaj aynı grupta, biraz daha uzun olsun ki saatin nereye düştüğü görünsün.');
    await b.waitFor('.dm-item'); await b.clickSel('.dm-item'); await b.waitText('Selam!'); await send(b, 'Merhaba, ben Sunucu düzenindeyim.');
    await a.waitText('ben Sunucu düzenindeyim');
    const [mine, theirs] = await a.js(`['.message.mine .message-body', '.message:not(.mine) .message-body'].map(s => document.querySelector(s).getBoundingClientRect().left)`);
    if (!(mine > theirs)) throw new Error('kendi mesajım sağda değil');
    if (await a.js(`!!document.querySelector('.message-author')`)) throw new Error('birebir sohbette yazar adı var');
    await a.shot('layout-chat-02-dm'); }, a);
  await step('Listede son mesaj ve saat görünür', async () => {
    await a.until(`/ben Sunucu düzenindeyim[^]*/.test(document.querySelector('.dm-item')?.textContent) && /\\d\\d:\\d\\d/.test(document.querySelector('.dm-item time')?.textContent)`, 'önizleme yok'); }, a);
  await step('Topluluk oluşturulur; önce kanal listesi gelir', async () => {
    await a.clickSel('button[title="Yeni"]'); await a.click('Topluluk oluştur', '.menu button'); await a.waitText('Topluluk adı');
    await a.type('.modal input', 'Işık Kulübü'); await a.click('Oluştur', '.modal button'); await a.waitFor('.channel-item'); await a.waitText('bir kanal seç');
    if (await a.js(`/sunucu/i.test(document.querySelector('.panes').innerText)`)) throw new Error('"sunucu" yazısı kalmış');
    await a.shot('layout-chat-03-topluluk'); await a.click('genel', '.channel-item a'); await a.waitText('#genel kanalına'); }, a);
  await step('Kanalda yazar adı, bilgi panelinde üyeler görünür', async () => {
    await a.clickSel('button[title="Arkadaşlarını davet et"]'); await a.waitText('Işık Kulübü topluluğuna davet et');
    await a.until(`document.querySelector('.modal input[readonly]')?.value.includes('/invite/')`, 'bağlantı yok');
    const link = await a.js(`document.querySelector('.modal input[readonly]').value`); await a.clickSel('.modal button[aria-label="Kapat"]');
    await b.goto(link); await b.click('Sunucuya katıl', 'button'); await b.waitFor('.composer textarea'); await send(b, 'Kanaldan selam'); await a.waitFor('.message.with-author .message-author');
    await send(a, 'Hoş geldin Kaan'); await a.waitText('Hoş geldin Kaan'); await b.waitText('Hoş geldin Kaan');
    await a.clickSel('.channel-header .header-person'); await a.waitFor('.info-pane'); await a.waitText('Çevrimiçi — 2'); await a.shot('layout-chat-04-kanal'); }, a);
  await step('Topluluk ayarları topluluk diye adlandırılır', async () => {
    await a.serverMenu('Topluluk ayarları'); await a.waitFor('.settings-frame'); await a.waitText('Topluluğu sil');
    if (await a.js(`/sunucu/i.test(document.querySelector('.settings-frame').innerText)`)) throw new Error('"sunucu" yazısı kalmış');
    await a.shot('layout-chat-05-topluluk-ayarlari'); await a.clickSel('.settings-close'); await a.waitFor('.composer'); }, a);
  await step('Arama ve süzgeç (ı/i ayrımı yapmaz)', async () => {
    await a.clickSel('a[title="Sohbetlere dön"]'); await a.waitFor('.filter-chips'); await a.type('.side-search input', 'isik');
    await a.until(`document.querySelectorAll('.community-row').length === 0`, 'ş/s ayrı olmalı'); await a.type('.side-search input', 'IŞIK');
    await a.until(`document.querySelectorAll('.community-row').length === 1 && !document.querySelector('.dm-item')`, 'arama çalışmadı'); await a.type('.side-search input', '');
    await a.click('Kişiler', '.filter-chips button'); await a.until(`document.querySelector('.dm-item') && !document.querySelector('.community-row')`, 'süzgeç çalışmadı');
    await a.click('Tümü', '.filter-chips button'); await a.waitFor('.community-row'); }, a);
  await step('Durum menüsü', async () => { await a.setStatus('Boşta'); await a.waitFor('.user-panel-main .presence-idle'); await a.until(`!document.querySelector('.menu')`, 'menü kapanmadı'); }, a);
  await step('Açık tema', async () => {
    await a.clickSel('a[title="Ayarlar"]'); await a.click('Görünüm', '.settings-nav button'); await a.click('Açık', '.segmented button'); await a.waitFor('.theme-light');
    await a.clickSel('.settings-close'); await a.clickSel('.dm-item'); await a.waitFor('.composer'); await a.waitText('Selam!'); await a.shot('layout-chat-06-acik'); }, a);
  await step('Gönderilemeyen mesaj balonda kalır, tekrar denenir', async () => {
    const net = offline => a.c.cmd('Network.emulateNetworkConditions', { offline, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
    await a.c.cmd('Network.enable'); await net(true); await send(a, 'Bağlantısız mesaj'); await a.waitFor('.message.failed'); await a.shot('layout-chat-11-hata');
    a.logs.length = 0; // bağlantıyı bilerek kestik
    await net(false); await a.click('Tekrar dene', '.message.failed button'); await a.until(`!document.querySelector('.message.pending') && document.querySelector('.message-list').textContent.includes('Bağlantısız mesaj')`, 'gönderilmedi'); }, a);
  await step('Dar ekran: liste → sohbet → geri', async () => {
    await size(a, 420); await a.until(`${visible('.composer')} && !${visible('.side-pane')}`, 'tek panel değil'); await noOverflow(a); await a.shot('layout-chat-07-dar-sohbet');
    await a.clickSel('.channel-header .back-link'); await a.until(visible('.chat-list'), 'listeye dönmedi'); await noOverflow(a); await a.shot('layout-chat-08-dar-liste');
    await a.clickSel('.community-row'); await a.until(visible('.channel-item'), 'kanal listesi yok'); await sleep(400); if (!await a.js(visible('.channel-item'))) throw new Error('kanala kendiliğinden geçti');
    await a.clickSel('.channel-item a'); await a.until(visible('.composer'), 'kanal açılmadı'); await a.clickSel('.channel-header .back-link'); await a.until(visible('.channel-item'), 'kanallara dönmedi'); }, a);
  await step('Dar ekran: ayarlar ve kişiler', async () => {
    await a.clickSel('a[title="Ayarlar"]'); await a.until(`${visible('.settings-nav')} && !${visible('.settings-scroll')}`, 'önce liste gelmeli'); await a.shot('layout-chat-09-dar-ayarlar');
    await a.click('Profil', '.settings-nav button'); await a.until(visible('.settings-scroll'), 'bölüm açılmadı'); await noOverflow(a); await a.clickSel('.channel-header .back-link'); await a.until(visible('.settings-nav'), 'geri dönmedi');
    await a.clickSel('.settings-close'); await a.click('Kişiler', '.bottom-tabs a'); await a.until(visible('.friends-header'), 'kişiler görünmüyor'); await noOverflow(a); await a.shot('layout-chat-10-dar-kisiler'); await size(a, 1280); }, a);
  await step('Açık kanal silinince kanal listesine dönülür', async () => {
    await a.click('Sohbetler', '.bottom-tabs a'); await a.clickSel('.community-row'); await a.serverMenu('Kanal oluştur'); await a.type('.modal input[placeholder="yeni-kanal"]', 'gecici'); await a.click('Oluştur', '.modal button');
    await a.waitText('#gecici kanalına'); await a.clickSel('.channel-item.active button[title="Kanalı düzenle"]'); await a.click('Kanalı sil', '.modal button'); await a.click('Emin misin', '.modal button');
    await a.until(`/^\\/servers\\/[^/]+$/.test(location.pathname)`, 'kanal listesine dönmedi'); await a.waitText('bir kanal seç'); }, a);
  for (const p of [a, b]) if (p.logs.length) { console.log(p.name, 'konsol:', p.logs.slice(0, 8)); process.exitCode = 1; }
} finally { env.proc.kill(); }
