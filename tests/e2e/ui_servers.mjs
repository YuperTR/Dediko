import { launch, newPage, step, sleep } from './cdp.mjs';
const OUT = process.argv[2]; const APP = process.env.APP ?? 'http://localhost:8080';
const env = await launch(OUT); const n = Date.now().toString().slice(-6);
let a, b;
async function register(p, user) {
  await p.waitText('Hesap oluştur');
  await p.type('input', user, 0); await p.type('input', `${user}@ornek.com`, 1);
  await p.type('input', 'gizli1234', 2); await p.type('input', 'gizli1234', 3);
  await p.click('Kayıt ol', 'button');
}
try {
  a = await newPage(env, 'A'); b = await newPage(env, 'B');
  await step('A kayıt olur, sunucu listesi boş', async () => {
    await a.goto(APP + '/register'); await register(a, 'sahip' + n); await a.waitText('Henüz bir sunucuda değilsin'); }, a);
  await step('A sunucu oluşturur → #genel kanalına yönlenir', async () => {
    await a.click('Sunucu oluştur', 'button'); await a.waitFor('.modal');
    await a.type('.modal input', 'Rust Kulübü'); await a.click('Oluştur', '.modal button');
    await a.waitFor('.channel-header'); await a.waitText('genel');
    if (!(await a.url()).includes('/channels/')) throw new Error('kanal sayfasına geçmedi: ' + await a.url());
    const rail = await a.js(`document.querySelectorAll('.server-rail .server-icon').length`); if (rail !== 1) throw new Error('şeritte ' + rail + ' sunucu');
    await a.shot('servers-01-sunucu'); }, a);
  await step('A kanal oluşturur: "Proje Fikirleri" → proje-fikirleri (önizleme dahil)', async () => {
    await a.serverMenu('Kanal oluştur'); await a.waitFor('.modal');
    await a.type('.modal input[placeholder="yeni-kanal"]', 'Proje Fikirleri'); await a.waitText('Şöyle kaydedilecek: proje-fikirleri');
    await a.type('.modal input[maxlength="1024"]', 'Dönem projesi fikirleri');
    await a.shot('servers-02-kanal-olustur');
    await a.click('Oluştur', '.modal button'); await a.waitGone('Kanal oluştur');
    await a.waitText('Dönem projesi fikirleri'); }, a);
  await step('A kategori ve içinde sesli kanal oluşturur', async () => {
    await a.serverMenu('Kategori oluştur'); await a.type('.modal input', 'Sesli Odalar'); await a.click('Oluştur', '.modal button');
    for (let i = 0; i < 60 && !await a.js(`[...document.querySelectorAll('.category')].some(c => c.textContent.includes('Sesli Odalar'))`); i++) await sleep(150);
    await sleep(300); const up = await a.js(`[...document.querySelectorAll('.category-header span')].map(e => e.innerText).join('|')`);
    if (!up.includes('SESLİ ODALAR')) throw new Error('Türkçe büyük harf yanlış: ' + up);
    await a.js(`(() => { const cat = [...document.querySelectorAll('.category')].find(c => c.textContent.includes('Sesli Odalar')); cat.querySelector('button[title="Kanal oluştur"]').click(); })()`);
    await a.waitFor('.modal'); await a.js(`document.querySelectorAll('.modal .kind-picker input')[2].click()`);
    await a.type('.modal input[placeholder="yeni-kanal"]', 'Oyun Odası'); await a.click('Oluştur', '.modal button'); await a.waitGone('Kanal oluştur');
    const inCat = await a.js(`[...document.querySelectorAll('.category')].find(c => c.textContent.includes('Sesli Odalar')).textContent.includes('Oyun Odası')`);
    if (!inCat) throw new Error('sesli kanal kategoride değil'); }, a);
  let link;
  await step('A davet bağlantısı oluşturur', async () => {
    await a.clickSel('button[title="Arkadaşlarını davet et"]'); await a.waitFor('.modal');
    for (let i = 0; i < 50 && !(link = await a.js(`document.querySelector('.modal input[readonly]').value`)).includes('/invite/'); i++) await sleep(150);
    if (!link.includes('/invite/')) throw new Error('bağlantı yok: ' + link);
    await a.shot('servers-03-davet'); await a.clickSel('.modal button[aria-label="Kapat"]'); await a.waitGone('Davet bağlantısı'); }, a);
  await step('B (giriş yapmamış) bağlantıyı açar → girişe yönlenir', async () => {
    await b.goto(link); await b.waitText('Tekrar hoş geldin'); }, b);
  await step('B kayıt olur → davet sayfasına geri döner', async () => {
    await b.click('Kayıt ol', 'a'); await register(b, 'misafir' + n); await b.waitText('Seni şu sunucuya davet ettiler'); await b.waitText('Rust Kulübü');
    await b.shot('servers-04-davet-sayfasi'); }, b);
  await step('B katılır → sunucu açılır, şeritte görünür', async () => {
    await b.click('Sunucuya katıl', 'button'); await b.waitFor('.channel-header');
    const owner = await b.js(`!!document.querySelector('button[title="Kanal oluştur"], button[title="Kanalı düzenle"]')`); if (owner) throw new Error('B sahip kontrollerini görüyor');
    await b.waitText('Çevrimiçi — 2'); await b.shot('servers-05-b-sunucuda'); }, b);
  await step('A kanalı düzenler: kategoriden çıkarır, konuyu siler', async () => {
    await a.goto(APP); await a.waitFor('.server-rail a[href^="/servers/"]'); await a.clickSel('.server-rail a[href^="/servers/"]'); await a.waitFor('.channel-item');
    await a.waitText('Çevrimiçi — 2');
    await a.js(`[...document.querySelectorAll('.channel-item')].find(c => c.innerText.includes('proje-fikirleri')).querySelector('button').click()`);
    await a.waitFor('.modal'); await a.type('.modal input', '', 1); await a.select('.modal select', '');
    await a.click('Kaydet', '.modal button'); await a.waitGone('Kanalı düzenle');
    const where = await a.js(`[...document.querySelectorAll('.channel-list > .channel-item')].map(c => c.innerText.trim()).join('|')`);
    if (!where.includes('proje-fikirleri')) throw new Error('kategorisiz değil: ' + where); }, a);
  await step('A sunucu ayarları: ad değiştirir, davet listede görünür', async () => {
    await a.serverMenu('Sunucu ayarları'); await a.waitFor('.settings-nav');
    await a.type('input[maxlength="100"]', 'Rust Kulübü 2026'); await a.click('Kaydet', 'button'); await a.waitText('Kaydedildi'); await a.click('Davetler', '.settings-nav button');
    const code = link.split('/').pop(); await a.waitText(code); await a.waitText('1');
    await a.shot('servers-06-sunucu-ayarlari'); }, a);
  await step('B ayarlar → sadece "ayrıl" görür, ayrılır', async () => {
    await b.serverMenu('Sunucudan ayrıl'); await b.waitFor('.danger-zone');
    if (await b.js(`document.body.innerText.includes('Sunucuyu sil')`)) throw new Error('B silme seçeneğini görüyor');
    await b.click('Sunucudan ayrıl', '.danger-zone button'); await b.click('Emin misin?', 'button'); await b.waitText('Henüz bir sunucuda değilsin'); }, b);
  await step('A sunucuyu siler (ad yazılmadan buton kapalı)', async () => {
    await a.click('Sunucuyu sil', '.settings-nav button'); await a.waitFor('.danger-zone');
    const disabled = await a.js(`[...document.querySelectorAll('button')].find(e => e.innerText.includes('kalıcı olarak sil')).disabled`);
    if (!disabled) throw new Error('onaysız silme açık');
    const inputs = await a.js(`document.querySelectorAll('.danger-zone input').length`);
    await a.type('.danger-zone input', 'Rust Kulübü 2026'); await a.click('kalıcı olarak sil', 'button');
    await a.waitText('Henüz bir sunucuda değilsin'); }, a);
  for (const p of [a, b]) if (p.logs.length) console.log(p.name, 'konsol:', p.logs.slice(0, 8));
} finally { env.proc.kill(); }
