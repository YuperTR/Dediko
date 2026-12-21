// Arkadaşlık, engelleme, arama ve DM. API + WebSocket testi.
const API = process.env.API ?? 'http://localhost:3000/api'; const n = Date.now().toString().slice(-6);
const sleep = ms => new Promise(r => setTimeout(r, ms));
let fails = 0;
const ok = (cond, name, extra = '') => { console.log(cond ? '✓' : '✗', name, cond ? '' : JSON.stringify(extra)); if (!cond) fails++; };
for (let i = 0; i < 120; i++) { try { await fetch(API + '/health'); break; } catch { await sleep(1000); } }

async function user(name) {
  const r = await fetch(API + '/auth/register', { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ username: name + n, email: `${name}${n}@ornek.com`, password: 'gizli1234' }) });
  const cookie = r.headers.get('set-cookie').split(';')[0]; const me = await r.json();
  const call = async (method, path, body) => { const res = await fetch(API + path, { method, headers: { cookie, 'content-type': 'application/json' }, body: body && JSON.stringify(body) });
    const text = await res.text(); let b = null; try { b = JSON.parse(text); } catch { b = text; } return { status: res.status, body: b }; };
  return { me, id: me.id, cookie, call, events: [] };
}
const connect = u => new Promise((resolve, reject) => {
  const ws = new WebSocket(API.replace('http', 'ws') + '/ws', { headers: { cookie: u.cookie } });
  ws.onmessage = e => { const ev = JSON.parse(e.data); u.events.push(ev); if (ev.type === 'ready') resolve(ws); };
  ws.onerror = reject; u.ws = ws;
});
const got = (u, type, pred = () => true) => u.events.some(e => e.type === type && pred(e.data));
async function waitEv(u, type, pred, ms = 3000) { for (let t = 0; t < ms; t += 50) { if (got(u, type, pred)) return true; await sleep(50); } return false; }
const rel = async (u, o) => (await u.call('GET', '/relationships')).body.find(r => r.user.id === o.id)?.kind;

const a = await user('s_a'), b = await user('sxa'), c = await user('s_c');
await connect(a); await connect(b); await connect(c);

// Arama
let s = await a.call('GET', `/users/search?q=${encodeURIComponent('@SXA' + n)}`);
ok(s.status === 200 && s.body.length === 1 && s.body[0].id === b.id, 'Arama: @ ve büyük harfle bulur', s);
ok(s.body[0]?.presence === 'offline' && !('email' in s.body[0]), 'Arama çevrimiçi bilgisini ve e-postayı sızdırmaz', s.body[0]);
s = await b.call('GET', `/users/search?q=${encodeURIComponent('s_a' + n)}`);
ok(s.body.length === 1 && s.body[0].id === a.id, 'Arama: "_" joker sayılmaz', s.body.map(u => u.username));
ok((await a.call('GET', '/users/search?q=%25%25')).body.length === 0, 'Arama: "%%" herkesi döndürmez');
ok((await a.call('GET', '/users/search?q=s')).body.length === 0, 'Arama: tek harf boş döner');
ok(!(await a.call('GET', `/users/search?q=${n}`)).body.some(u => u.id === a.id), 'Arama: kendisi çıkmaz');

// İstek
ok((await a.call('PUT', `/friends/${a.id}`)).status === 400, 'Kendine istek gönderilemez');
ok((await a.call('PUT', `/friends/${crypto.randomUUID()}`)).status === 404, 'Olmayan kullanıcıya istek 404');
let r = await a.call('PUT', `/friends/${b.id}`);
ok(r.status === 200 && r.body.kind === 'outgoing' && r.body.user.presence === 'offline', 'A istek gönderir (B\'nin durumu görünmez)', r);
ok(await waitEv(b, 'relation_updated', d => d.kind === 'incoming' && d.user.id === a.id && d.user.presence === 'offline'), 'B isteği anında alır');
ok((await a.call('PUT', `/friends/${b.id}`)).body.kind === 'outgoing', 'A ikinci kez gönderince kendi isteğini kabul etmiş olmaz');
await b.call('DELETE', `/friends/${a.id}`);
ok(await waitEv(a, 'relation_removed', d => d.user_id === b.id), 'B reddedince A\'dan da kalkar');
await a.call('PUT', `/friends/${b.id}`);
r = await b.call('PUT', `/friends/${a.id}`);
ok(r.body.kind === 'friend' && r.body.user.presence === 'online', 'B kabul eder, A çevrimiçi görünür', r);
ok(await waitEv(a, 'relation_updated', d => d.kind === 'friend' && d.user.presence === 'online'), 'A kabul edildiğini anında görür');
const both = await Promise.all([a.call('PUT', `/friends/${c.id}`), c.call('PUT', `/friends/${a.id}`)]);
ok(both.every(x => x.status === 200) && await rel(a, c) === 'friend' && await rel(c, a) === 'friend', 'Aynı anda karşılıklı istek → arkadaş', both);

// Ortak sunucu olmadan durum yayını
await b.call('PUT', '/users/me/status', { status: 'idle', custom_status: 'Çayda' });
ok(await waitEv(a, 'presence_updated', d => d.user_id === b.id && d.presence === 'idle'), 'Arkadaşın durumu ortak sunucu olmadan gelir');
await sleep(200); ok(!got(c, 'presence_updated', d => d.user_id === b.id), 'Arkadaş olmayan C, B\'nin durumunu almaz');

// DM
ok((await a.call('POST', '/conversations', { user_id: a.id })).status === 400, 'Kendinle sohbet açılamaz');
r = await a.call('POST', '/conversations', { user_id: b.id }); const dm = r.body;
ok(r.status === 200 && dm.members.length === 1 && dm.members[0].id === b.id && dm.last_message === null, 'A, B ile DM açar', r);
ok((await b.call('GET', '/conversations')).body.length === 0, 'Boş DM karşı tarafta görünmez');
const race = await Promise.all([b.call('POST', '/conversations', { user_id: c.id }), c.call('POST', '/conversations', { user_id: b.id })]);
ok(race[0].body.id && race[0].body.id === race[1].body.id, 'İki taraf aynı anda açınca tek sohbet olur', race);
b.events.length = 0;
const m = await a.call('POST', `/channels/${dm.id}/messages`, { content: 'Selam!' });
ok(m.status === 201 && m.body.channel_id === dm.id, 'A DM gönderir', m);
ok(await waitEv(b, 'message_created', d => d.id === m.body.id), 'B mesajı anında alır');
const types = b.events.map(e => e.type);
ok(types.indexOf('conversation_updated') > -1 && types.indexOf('conversation_updated') < types.indexOf('message_created'), 'İlk mesajda sohbet, mesajdan önce gelir', types);
ok(got(b, 'conversation_updated', d => d.members[0].id === a.id), 'B\'ye giden sohbette karşı taraf A');
b.events.length = 0;
await a.call('POST', `/channels/${dm.id}/messages`, { content: 'İkinci' }); await waitEv(b, 'message_created');
ok(!got(b, 'conversation_updated'), 'Sonraki mesajlarda sohbet tekrar gönderilmez');
await sleep(200); ok(!got(c, 'message_created'), 'C, A ile B\'nin mesajlarını almaz');
ok((await c.call('GET', `/channels/${dm.id}/messages`)).status === 404, 'C geçmişi okuyamaz (404)');
ok((await c.call('POST', `/channels/${dm.id}/messages`, { content: 'x' })).status === 404, 'C yazamaz (404)');
r = await b.call('GET', `/channels/${dm.id}/messages`);
ok(r.body.map(x => x.content).join() === 'Selam!,İkinci', 'B geçmişi sırayla okur', r.body);
r = await b.call('GET', '/conversations');
ok(r.body[0]?.id === dm.id && r.body[0].last_message.content === 'İkinci', 'Liste: son mesajla en üstte', r.body);

// Engelleme
b.events.length = 0; a.events.length = 0;
r = await b.call('PUT', `/blocks/${a.id}`);
ok(r.body.kind === 'blocked', 'B, A\'yı engeller', r);
ok(await waitEv(a, 'relation_removed', d => d.user_id === b.id), 'A\'nın listesinden arkadaşlık düşer');
ok(!JSON.stringify(a.events).includes('block'), 'A engellendiğini olaylardan öğrenemez', a.events);
ok(await waitEv(a, 'conversation_updated', d => d.members[0].presence === 'offline' && d.members[0].custom_status === null), 'A, B\'yi artık DM\'de çevrimdışı görür');
r = await a.call('POST', `/channels/${dm.id}/messages`, { content: 'duyuyor musun' });
ok(r.status === 403, 'Engellenen A yazamaz (403)', r);
ok((await b.call('POST', `/channels/${dm.id}/messages`, { content: 'x' })).status === 403, 'Engelleyen B de yazamaz (403)');
ok((await a.call('PUT', `/friends/${b.id}`)).status === 403, 'A istek gönderemez (403)');
ok((await b.call('PUT', `/friends/${a.id}`)).status === 409, 'B engeli kaldırmadan istek gönderemez (409)');
ok((await a.call('GET', `/users/search?q=sxa${n}`)).body.length === 0, 'A aramada B\'yi bulamaz');
ok((await a.call('GET', `/channels/${dm.id}/messages`)).body.length === 2, 'Eski mesajlar okunabilir');
a.events.length = 0;
await b.call('PUT', '/users/me/status', { status: 'dnd', custom_status: null }); await sleep(300);
ok(!got(a, 'presence_updated', d => d.user_id === b.id), 'A artık B\'nin durumunu almaz');
const d = await user('s_d');
await d.call('PUT', `/blocks/${a.id}`);
ok((await a.call('POST', '/conversations', { user_id: d.id })).status === 403, 'Engelleyen kişiyle yeni DM açılamaz');
await b.call('DELETE', `/blocks/${a.id}`);
ok(await rel(b, a) === undefined && await rel(a, b) === undefined, 'Engel kalkınca ilişki kalmaz (arkadaşlık geri gelmez)');
ok((await a.call('POST', `/channels/${dm.id}/messages`, { content: 'döndüm' })).status === 201, 'Engel kalkınca yine yazılabilir');

ok((await fetch(API + '/relationships')).status === 401 && (await fetch(API + '/conversations')).status === 401, 'Oturumsuz erişim yok (401)');
for (const u of [a, b, c]) u.ws.close();
console.log(fails ? `\n${fails} test başarısız` : '\nHepsi geçti');
process.exit(fails ? 1 : 0);
