// Hesap güvenliği arayüzden: açık oturumlar, şifre değiştirme, giriş kilidi, yöneticinin şifre sıfırlaması.
// A Çalışma alanı, B Sohbet düzeninde; yönetici (ADMIN_USERS=yonetici) Sunucu düzeninde.
import { launch, newPage, sleep, step } from './cdp.mjs';
import { API, user } from './api.mjs';
const OUT = process.argv[2], APP = process.env.APP ?? 'http://localhost:8080', q = JSON.stringify;
const env = await launch(OUT);
const json = { 'content-type': 'application/json' };
const creds = { username: 'yonetici', email: 'yonetici@ornek.com', password: 'gizli1234' };
let r = await fetch(API + '/auth/register', { method: 'POST', headers: json, body: JSON.stringify(creds) });
if (r.status === 409) r = await fetch(API + '/auth/login', { method: 'POST', headers: json, body: JSON.stringify({ login: 'yonetici', password: 'gizli1234' }) });
const bossCookie = r.headers.get('set-cookie').split(';')[0];
const ua = await user('usea'), ub = await user('useb');
await ua.call('PATCH', '/users/me', { display_name: 'Ada' }); await ua.call('PATCH', '/users/me/settings', { layout: 'workspace' });
await ub.call('PATCH', '/users/me', { display_name: 'Berk' }); await ub.call('PATCH', '/users/me/settings', { layout: 'chat' });
// A'nın telefonundan da giriş yapılmış.
await fetch(API + '/auth/login', { method: 'POST', headers: { ...json, 'user-agent': 'Mozilla/5.0 (Linux; Android 14) Chrome/140.0 Mobile Safari/537.36' }, body: JSON.stringify({ login: ua.name, password: 'gizli1234' }) });

const open = async (name, cookie, url, sel) => {
  const p = await newPage(env, name);
  if (cookie) { const [k, v] = cookie.split('='); await p.c.cmd('Network.setCookie', { name: k, value: v, url: APP, httpOnly: true }); }
  await p.goto(url); await p.waitFor(sel); return p;
};
const press = (p, sel, text) => p.until(`(() => { const e = [...document.querySelectorAll(${q(sel)})].find(e => e.textContent.includes(${q(text)})); if (!e || e.disabled) return false; e.click(); return true; })()`, `${text} basılamadı`);
const account = async p => { await press(p, '.settings-nav button, .settings-list a, .settings-list button', 'Hesap'); await p.waitFor('.sessions-card'); };
const fill = (p, n, v) => p.type('.password-card input', v, n);

let a, b, boss, login;
try {
  a = await open('A', ua.cookie, `${APP}/settings`, '.settings-nav, .settings-list');
  await step('A açık oturumlarını görür ve telefondan çıkış yapar', async () => {
    await account(a); await a.until(`document.querySelectorAll('.session-row').length === 2`, 'iki oturum');
    await a.waitText('Chrome · Android'); await a.waitText('Bu cihaz'); await a.js(`document.querySelector('.sessions-card').scrollIntoView()`); await a.shot('guvenlik-01-oturumlar-calisma');
    await press(a, '.session-row button', 'Çıkış yap'); await a.until(`document.querySelectorAll('.session-row').length === 1`, 'telefon gitmedi'); }, a);
  await step('Şifre değiştirme: tekrar uymazsa uyarır, sonra değişir', async () => {
    await fill(a, 0, 'gizli1234'); await fill(a, 1, 'yepyeni123'); await fill(a, 2, 'yepyeni124');
    await press(a, '.password-card button', 'Şifreyi değiştir'); await a.waitText('Yeni şifreler aynı değil');
    await fill(a, 2, 'yepyeni123'); await press(a, '.password-card button', 'Şifreyi değiştir'); await a.waitText('Şifren değişti');
    await a.until(`[...document.querySelectorAll('.password-card input')].every(i => !i.value)`, 'kutular boşalmadı'); await a.shot('guvenlik-02-sifre-degisti'); }, a);
  await step('Giriş sayfasında 5 hatalı denemeden sonra bekleme uyarısı', async () => {
    login = await open('G', null, `${APP}/login`, 'form');
    for (let i = 0; i < 5; i++) {
      await login.type('input', ub.name, 0); await login.type('input', 'yanlis' + i, 1); await press(login, 'button', 'Giriş yap'); await login.waitText('hatalı'); await sleep(200);
    }
    await login.type('input', 'gizli1234', 1); await press(login, 'button', 'Giriş yap'); await login.waitText('dakika sonra tekrar dene'); await login.shot('guvenlik-03-giris-kilidi'); }, login);
  await step('Yönetici B’nin şifresini sıfırlar; B geçici şifreyle girer', async () => {
    boss = await open('Y', bossCookie, `${APP}/admin`, '.admin-page');
    await press(boss, '.admin-page button, .admin-page a', 'Kullanıcı'); await boss.waitFor('.admin-toolbar input');
    await boss.type('.admin-toolbar input', ub.name); await boss.until(`document.querySelectorAll('.admin-table tbody tr').length === 1`, 'B bulunamadı');
    await press(boss, '.admin-table button', 'Şifreyi sıfırla'); await press(boss, '.modal button', 'Şifreyi sıfırla');
    await boss.waitFor('.temp-password'); const temp = await boss.js(`document.querySelector('.temp-password').textContent`);
    if (!/^[A-Za-z0-9]{12}$/.test(temp)) throw new Error('şifre: ' + temp);
    await boss.shot('guvenlik-04-gecici-sifre'); await press(boss, '.modal button', 'Tamam');
    await login.type('input', ub.name, 0); await login.type('input', temp, 1); await press(login, 'button', 'Giriş yap');
    await login.waitFor('.ui-chat'); await login.shot('guvenlik-05-gecici-sifreyle-giris'); }, boss);
  await step('Sohbet düzeninde de Hesap ekranı', async () => {
    await login.goto(`${APP}/settings`); await account(login); await login.waitFor('.password-card'); await login.shot('guvenlik-06-hesap-sohbet'); }, login);
  for (const p of [a, boss, login]) if (p.logs.some(l => l.startsWith('EXC'))) throw new Error(`[${p.name}] hata: ${p.logs.join(' | ')}`);
  console.log('\nHepsi geçti');
} catch (e) {
  for (const p of [a, b, boss, login].filter(Boolean)) if (p.logs.length) console.log(p.name, p.logs.slice(-5).join(' | '));
  process.exitCode = 1;
} finally { env.proc.kill(); }
