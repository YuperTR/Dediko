// Sunucu düzenine özgü parçalar: katlanan kategoriler, üye listesi, menüler, tam ekran ayarlar.
import { launch, newPage, step, sleep } from './cdp.mjs';
const OUT = process.argv[2]; const APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT); const n = Date.now().toString().slice(-6);
try {
  const a = await newPage(env, 'A'), b = await newPage(env, 'B');
  for (const [p, user] of [[a, 'deniz' + n], [b, 'ekin' + n]]) {
    await p.goto(APP + '/register'); await p.waitText('Hesap oluştur');
    for (const [i, v] of [user, `${user}@ornek.com`, 'gizli1234', 'gizli1234'].entries()) await p.type('input', v, i);
    await p.click('Kayıt ol', 'button'); await p.waitText('Merhaba,');
  }
  await step('Pencere açılınca odak kutuda, Esc kapatır', async () => {
    await a.clickSel('button[title="Sunucuya katıl"]'); await a.until(`document.activeElement?.matches('.modal input')`, 'odak kutuda değil');
    await a.key('Escape', 'Escape', 27); await a.until(`!document.querySelector('.modal')`, 'Esc kapatmadı'); }, a);
  await step('Sunucu menüsü açılır, Esc kapatır', async () => {
    await a.clickSel('button[title="Sunucu oluştur"]'); await a.type('.modal input', 'Düzen Testi'); await a.click('Oluştur', '.modal button');
    await a.clickSel('.server-menu-button'); await a.waitFor('.menu'); await a.shot('layout-server-01-menu');
    await a.key('Escape', 'Escape', 27); await a.until(`!document.querySelector('.menu')`, 'Esc kapatmadı'); }, a);
  await step('Kategori katlanınca sadece açık kanal kalır', async () => {
    await a.js(`document.querySelector('.category button[title="Kanal oluştur"]').click()`); await a.waitFor('.modal');
    await a.type('.modal input[placeholder="yeni-kanal"]', 'ikinci'); await a.click('Oluştur', '.modal button');
    await a.until(`document.querySelectorAll('.category .channel-item').length === 2 && document.querySelector('.channel-item.active')?.textContent.includes('ikinci')`, 'kanal açılmadı');
    await a.clickSel('.category-toggle'); await a.until(`[...document.querySelectorAll('.category .channel-item')].map(e => e.textContent.trim()).join() === 'ikinci'`, 'katlanmadı');
    await a.clickSel('.category-toggle'); await a.until(`document.querySelectorAll('.category .channel-item').length === 2`, 'açılmadı'); }, a);
  await step('Üyeler çevrimiçi ve çevrimdışı diye ayrılır', async () => {
    await a.clickSel('button[title="Arkadaşlarını davet et"]'); await a.until(`document.querySelector('.modal input[readonly]')?.value.includes('/invite/')`, 'bağlantı yok');
    const link = await a.js(`document.querySelector('.modal input[readonly]').value`); await a.clickSel('.modal button[aria-label="Kapat"]');
    await b.goto(link); await b.click('Sunucuya katıl', 'button'); await a.waitText('Çevrimiçi — 2');
    await b.setStatus('Görünmez'); await a.waitText('Çevrimdışı — 1'); await a.waitText('Çevrimiçi — 1');
    await b.until(`document.querySelector('.user-panel-main .presence-offline')`, 'kendi panelinde görünmez değil'); await a.shot('layout-server-02-uyeler'); }, a);
  await step('Üye listesi gizlenir, kanal değişince gizli kalır', async () => {
    await a.clickSel('.members-toggle'); await a.until(`!document.querySelector('.member-list')`, 'gizlenmedi');
    await a.click('genel', '.channel-item a'); await a.waitText('#genel kanalına'); if (await a.js(`!!document.querySelector('.member-list')`)) throw new Error('geri geldi');
    await a.clickSel('.members-toggle'); await a.waitFor('.member-list'); }, a);
  await step('Ayarlar tam ekran açılır, Esc aynı kanala döndürür', async () => {
    const url = await a.url(); await a.clickSel('.user-panel a[title="Ayarlar"]'); await a.waitFor('.settings-frame'); await a.shot('layout-server-03-ayarlar');
    await sleep(300); await a.key('Escape', 'Escape', 27); await a.until(`location.pathname === ${JSON.stringify(url)}`, 'geri dönmedi'); }, a);
  await step('Sunucu ayarlarında bölümler arasında geçilir', async () => {
    await a.serverMenu('Sunucu ayarları'); await a.waitFor('.settings-frame'); await a.click('Davetler', '.settings-nav button'); await a.waitText('Geçerli davetler');
    await a.shot('layout-server-04-sunucu-ayarlari'); await a.clickSel('.settings-close'); await a.waitFor('.channel-header'); }, a);
  await step('Açık tema', async () => {
    await a.clickSel('.user-panel a[title="Ayarlar"]'); await a.click('Görünüm', '.settings-nav button'); await a.click('Açık', '.segmented button');
    await a.waitFor('.theme-light'); await a.shot('layout-server-05-acik-ayarlar'); await a.clickSel('.settings-close'); await a.waitFor('.channel-header');
    await a.type('.composer textarea', 'Açık temada ilk mesaj'); await a.key('Enter', 'Enter', 13); await a.waitFor('.message-author'); await a.shot('layout-server-06-acik');
    await a.click('ekin', '.member'); await a.waitFor('.modal'); await a.shot('layout-server-07-profil'); }, a);
  await step('Dar ekranda taşma yok, üye listesi gizli', async () => {
    await a.key('Escape', 'Escape', 27); await a.until(`!document.querySelector('.modal')`, 'profil kapanmadı');
    await a.c.cmd('Emulation.setDeviceMetricsOverride', { width: 700, height: 800, deviceScaleFactor: 1, mobile: false });
    await a.until(`getComputedStyle(document.querySelector('.member-list')).display === 'none'`, 'üye listesi görünüyor');
    await a.shot('layout-server-08-dar'); await a.clickSel('.user-panel a[title="Ayarlar"]'); await a.waitFor('.settings-frame');
    await a.click('Görünüm', '.settings-nav button'); await a.click('Sıkışık', '.segmented button'); await a.click('Koyu', '.segmented button'); await a.waitFor('.density-compact.theme-dark');
    if (await a.js(`document.documentElement.scrollWidth > innerWidth`)) throw new Error('yatay taşma var'); await a.shot('layout-server-09-dar-ayarlar'); }, a);
  for (const p of [a, b]) if (p.logs.length) { console.log(p.name, 'konsol:', p.logs.slice(0, 8)); process.exitCode = 1; }
} finally { env.proc.kill(); }
