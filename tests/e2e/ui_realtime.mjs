import { launch, newPage, step, sleep } from './cdp.mjs';
import { execSync, spawn } from 'node:child_process';
import { openSync } from 'node:fs';
const OUT = process.argv[2]; const APP = process.env.APP ?? 'http://localhost:8080'; const API = process.env.API ?? 'http://localhost:3000/api';
const env = await launch(OUT); const n = Date.now().toString().slice(-6);
async function register(p, user) {
  await p.waitText('Hesap oluştur');
  await p.type('input', user, 0); await p.type('input', `${user}@ornek.com`, 1);
  await p.type('input', 'gizli1234', 2); await p.type('input', 'gizli1234', 3);
  await p.click('Kayıt ol', 'button');
}
// Yazma kutusuna yazıp Enter'a basar (gerçek klavye olayıyla).
async function say(p, text) {
  await p.type('.composer textarea', text);
  await p.c.cmd('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await p.c.cmd('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
}
const msgs = p => p.js(`[...document.querySelectorAll('.message:not(.pending) .message-content')].map(e => e.textContent)`);
let a, b;
try {
  a = await newPage(env, 'A'); b = await newPage(env, 'B');
  let link, channelUrl;
  await step('A kayıt olur, sunucu kurar, davet bağlantısı alır', async () => {
    await a.goto(APP + '/register'); await register(a, 'ali' + n); await a.waitText('Henüz bir sunucuda');
    await a.click('Sunucu oluştur', 'button'); await a.type('.modal input', 'Sohbet Testi'); await a.click('Oluştur', '.modal button');
    await a.waitFor('.composer textarea'); await a.waitText('kanalına hoş geldin');
    channelUrl = APP + await a.url();
    await a.clickSel('button[title="Arkadaşlarını davet et"]');
    for (let i = 0; i < 50 && !(link = await a.js(`document.querySelector('.modal input[readonly]').value`)).includes('/invite/'); i++) await sleep(150);
    await a.clickSel('.modal button[aria-label="Kapat"]'); }, a);
  await step('B kayıt olup katılınca A\'nın üye listesi kendiliğinden güncellenir', async () => {
    await b.goto(link); await b.waitText('Tekrar hoş geldin'); await b.click('Kayıt ol', 'a'); await register(b, 'berk' + n);
    await b.click('Sunucuya katıl', 'button'); await b.waitFor('.composer textarea');
    await a.waitText('Çevrimiçi — 2'); }, a);
  await step('B mesaj yazar (Enter) → A sayfayı yenilemeden görür', async () => {
    await say(b, 'Merhaba Ali! 👋'); await b.waitText('Merhaba Ali! 👋'); await a.waitText('Merhaba Ali! 👋');
    const box = await b.js(`document.querySelector('.composer textarea').value`); if (box !== '') throw new Error('kutu temizlenmedi: ' + box); }, a);
  await step('Shift+Enter yeni satır ekler, göndermez', async () => {
    await a.type('.composer textarea', 'ilk satır');
    await a.c.cmd('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 8 });
    await a.c.cmd('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, modifiers: 8 });
    await sleep(300);
    if ((await msgs(a)).includes('ilk satır')) throw new Error('Shift+Enter gönderdi');
    await say(a, 'ilk satır\nikinci satır'); await b.waitText('ikinci satır');
    const lines = await b.js(`[...document.querySelectorAll('.message-content')].find(e => e.textContent.includes('ikinci satır')).innerText`);
    if (!lines.includes('\n')) throw new Error('satır sonu yok: ' + JSON.stringify(lines)); }, b);
  await step('Aynı kişinin art arda mesajları gruplanır', async () => {
    await say(a, 'bir'); await a.waitText('bir'); await say(a, 'iki');
    for (let i = 0; i < 60 && !(await msgs(b)).includes('iki'); i++) await sleep(150);
    const grouped = await b.js(`[...document.querySelectorAll('.message')].filter(m => m.querySelector('.message-content')?.textContent === 'iki' && m.classList.contains('grouped')).length`);
    if (grouped !== 1) throw new Error('gruplanmadı');
    await b.waitText('Bugün'); await b.shot('realtime-01-sohbet'); }, b);
  await step('A yeni kanal açar → B\'nin kanal listesinde anında belirir', async () => {
    await a.serverMenu('Kanal oluştur'); await a.type('.modal input[placeholder="yeni-kanal"]', 'ödevler'); await a.click('Oluştur', '.modal button');
    await a.waitText('ödevler kanalına hoş geldin'); await b.waitFor('.channel-item a[href*="/channels/"]');
    await b.waitText('ödevler'); }, b);
  await step('B "rahatsız etmeyin" olur → A\'nın listesinde kırmızı nokta', async () => {
    await b.clickSel('.server-rail a[href="/"]'); await b.setStatus('Rahatsız etmeyin');
    for (let i = 0; i < 60; i++) { if (await a.js(`[...document.querySelectorAll('.member')].some(m => m.textContent.includes('berk') && m.querySelector('.presence-dnd'))`)) return; await sleep(150); }
    throw new Error('A dnd görmedi'); }, a);
  await step('Eski mesajlar: 60 mesaj sonra ilk açılışta 50, yukarı kaydırınca hepsi', async () => {
    const cid = channelUrl.split('/').pop();
    await b.js(`(async () => { for (let i = 1; i <= 60; i++) await fetch('${API}/channels/${cid}/messages', { method: 'POST', credentials: 'include', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ content: 'toplu ' + i }) }); })()`);
    await b.goto(channelUrl); await b.waitText('toplu 60');
    const first = (await msgs(b)).length; if (first !== 50) throw new Error('ilk sayfa ' + first);
    if (await b.js(`document.body.textContent.includes('kanalına hoş geldin')`)) throw new Error('giriş metni erken görünüyor');
    await b.js(`(() => { const s = document.querySelector('.message-scroller'); s.scrollTop = -s.scrollHeight; s.dispatchEvent(new Event('scroll')); })()`);
    await b.waitText('kanalına hoş geldin'); await b.waitText('Merhaba Ali!');
    const all = (await msgs(b)).length; if (all !== 64) throw new Error('toplam ' + all); }, b);
  // Çalışan sunucuyu kapatıp yeniden başlatır; sadece istenirse (run.sh --restart).
  // Test sunucusu ayrıysa STOP_SERVER ve START_SERVER onun komutlarını verir.
  if (process.env.RESTART_SERVER) {
  await step('Sunucu kapanınca uyarı çıkar; kopukken gönderilen mesaj "Gönderilemedi" olur', async () => {
    await a.goto(channelUrl); await a.waitText('toplu 60');
    execSync(process.env.STOP_SERVER ?? 'pkill -f "target/debug/server$"');
    await a.waitText('Bağlantı koptu'); await say(a, 'kopukken yazdım'); await a.waitText('Gönderilemedi');
    await a.shot('realtime-02-baglanti-koptu'); }, a);
  await step('Sunucu geri gelince otomatik bağlanır; "Tekrar dene" mesajı iletir', async () => {
    const log = openSync(`${OUT}/server-restart.log`, 'a');
    spawn('sh', ['-c', process.env.START_SERVER ?? 'exec cargo run -q -p server'], { cwd: new URL('../..', import.meta.url).pathname, detached: true, stdio: ['ignore', log, log] }).unref();
    await a.waitGone('Bağlantı koptu', 90000);
    await a.click('Tekrar dene', 'button'); await a.waitGone('Gönderilemedi');
    await b.waitText('kopukken yazdım', 20000); }, a);
  }
  await step('Çıkış yapınca WebSocket kapanır (B, A\'yı çevrimdışı görür)', async () => {
    await a.goto(APP + '/settings'); await a.click('Hesap', 'button'); await a.click('Çıkış yap', 'button'); await a.waitText('Tekrar hoş geldin');
    for (let i = 0; i < 80; i++) { if (await b.js(`[...document.querySelectorAll('.member')].some(m => m.textContent.includes('ali') && m.querySelector('.presence-offline'))`)) return; await sleep(150); }
    throw new Error('B, A\'yı hâlâ çevrimiçi görüyor'); }, b);
  for (const p of [a, b]) if (p.logs.length) console.log(p.name, 'konsol:', p.logs.slice(0, 8));
} finally { env.proc.kill(); }
