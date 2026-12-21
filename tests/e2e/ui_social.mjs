import { launch, newPage, step, sleep } from './cdp.mjs';
const OUT = process.argv[2]; const APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT); const n = Date.now().toString().slice(-6);
async function register(p, user) {
  await p.goto(APP + '/register'); await p.waitText('Hesap oluştur');
  await p.type('input', user, 0); await p.type('input', `${user}@ornek.com`, 1);
  await p.type('input', 'gizli1234', 2); await p.type('input', 'gizli1234', 3);
  await p.click('Kayıt ol', 'button'); await p.waitText('Henüz bir sunucuda');
}
async function say(p, text) {
  await p.waitFor('.composer textarea'); await p.type('.composer textarea', text);
  for (const type of ['keyDown', 'keyUp']) await p.c.cmd('Input.dispatchKeyEvent', { type, key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
}
async function until(p, expr, what) { for (let i = 0; i < 80; i++) { if (await p.js(expr)) return; await sleep(150); } throw new Error(`[${p.name}] ${what}`); }
const tab = (p, name) => p.click(name, '[role=tab]');
let a, b;
try {
  a = await newPage(env, 'A'); b = await newPage(env, 'B');
  await register(a, 'ayse' + n); await register(b, 'burak' + n);
  await step('A arar, bulur, istek gönderir', async () => {
    await a.click('Arkadaşlar', 'a'); await tab(a, 'Arkadaş ekle');
    await a.waitText('en az 2 harf'); await a.type('input[type=search]', 'burak' + n); await a.waitFor('.person-row');
    await a.shot('social-01-arama'); await a.click('Arkadaş ekle', '.person-row button'); await a.waitText('İstek gönderildi'); }, a);
  await step('B\'de rozet kendiliğinden belirir, isteği kabul eder', async () => {
    await b.waitFor('.rail-badge'); await b.click('Arkadaşlar', 'a'); await tab(b, 'Bekleyen'); await b.waitText('Sana arkadaşlık isteği');
    await b.shot('social-02-istek'); await b.click('Kabul et', 'button'); await b.waitText('Bekleyen istek yok');
    await until(b, `!document.querySelector('.rail-badge')`, 'rozet kalkmadı'); }, b);
  await step('A, B\'yi çevrimiçi arkadaş olarak görür', async () => {
    await tab(a, 'Çevrimiçi'); await until(a, `!!document.querySelector('.person-row .presence-online')`, 'çevrimiçi değil'); }, a);
  await step('A DM açıp yazar → B\'nin listesinde sohbet belirir', async () => {
    await a.click('Mesaj gönder', '.person-row button'); await a.waitText('mesajlaşmanın başlangıcı');
    await say(a, 'Selam Burak!'); await until(b, `document.querySelector('.dm-item')?.textContent.includes('Selam Burak!')`, 'sohbet gelmedi');
    await b.clickSel('.dm-item'); await b.waitFor('.message-content'); await say(b, 'Selam Ayşe, nasılsın?');
    await until(a, `[...document.querySelectorAll('.message-content')].some(e => e.textContent.includes('nasılsın'))`, 'yanıt gelmedi');
    await until(a, `document.querySelector('.dm-item')?.textContent.includes('nasılsın')`, 'önizleme güncellenmedi');
    await a.shot('social-03-dm'); }, a);
  await step('Sayfa yenilenince sohbet ve mesajlar durur', async () => {
    const url = await a.url(); await a.goto(APP + url); await a.waitFor('.message-content');
    await until(a, `document.querySelectorAll('.message-content').length === 2`, 'mesaj sayısı'); }, a);
  await step('B durumunu değiştirir → A\'nın DM başlığı güncellenir', async () => {
    await b.click('Ana sayfa', '.home-link'); await b.setStatus('Rahatsız etmeyin');
    await until(a, `!!document.querySelector('.channel-header .presence-dnd')`, 'durum gelmedi'); }, a);
  await step('B profilden A\'yı engeller → B yazamaz, A\'nın mesajı reddedilir', async () => {
    await b.clickSel('.dm-item'); await b.clickSel('.header-person'); await b.waitFor('.modal'); await b.shot('social-04-profil');
    await b.click('Engelle', '.modal button'); await b.waitText('Bu kişiyi engelledin');
    await b.clickSel('.modal button[aria-label="Kapat"]');
    await say(a, 'engelli mesaj'); await a.waitText('Bu kişiye mesaj gönderemezsin'); await a.shot('social-05-engelli'); }, a);
  await step('B engeli kaldırır → A "Tekrar dene" ile gönderir', async () => {
    await b.click('Arkadaşlar', 'a'); await tab(b, 'Engellenen'); await b.waitFor('.person-row'); await b.click('Engeli kaldır', 'button');
    await b.waitText('Engellediğin kimse yok'); await a.click('Tekrar dene', 'button');
    await until(b, `document.querySelector('.dm-item')?.textContent.includes('engelli mesaj')`, 'mesaj gelmedi'); }, a);
  await step('Sunucu üyesine tıklayınca profil açılır, oradan DM\'e geçilir', async () => {
    await a.click('Ana sayfa', '.home-link'); await a.click('Sunucu oluştur', 'button'); await a.type('.modal input', 'Profil Testi'); await a.click('Oluştur', '.modal button');
    await a.clickSel('button[title="Arkadaşlarını davet et"]'); let link = '';
    for (let i = 0; i < 50 && !(link || '').includes('/invite/'); i++) { link = await a.js(`document.querySelector('.modal input[readonly]')?.value`); await sleep(150); }
    await a.clickSel('.modal button[aria-label="Kapat"]');
    await b.goto(link); await b.click('Sunucuya katıl', 'button'); await b.waitText('Çevrimiçi — 2');
    await a.waitText('Çevrimiçi — 2'); await a.click('burak', '.member'); await a.waitFor('.modal .relation-actions');
    await a.click('Mesaj gönder', '.modal button'); await until(a, `location.pathname.startsWith('/dm/') && !document.querySelector('.modal')`, 'DM açılmadı'); }, a);
  await step('Olmayan DM adresi arkadaşlara yönlendirir', async () => {
    await a.goto(APP + '/dm/00000000-0000-0000-0000-000000000000'); await until(a, `location.pathname === '/friends'`, 'yönlenmedi'); }, a);
  for (const p of [a, b]) console.log(p.name, 'konsol:', p.logs.length ? p.logs.slice(0, 8) : 'temiz');
} finally { env.proc.kill(); }
