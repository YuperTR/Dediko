// WebSocket ve mesaj API testi: iki kullanıcı, olayların doğru kişilere gittiğini kontrol eder.
const API = process.env.API ?? 'http://localhost:3000/api'; const n = Date.now().toString().slice(-6);
const sleep = ms => new Promise(r => setTimeout(r, ms));
let fails = 0;
const ok = (cond, name, extra = '') => { console.log(cond ? '✓' : '✗', name, cond ? '' : extra); if (!cond) fails++; };
for (let i = 0; i < 60; i++) { try { await fetch(API + '/health'); break; } catch { await sleep(1000); } }

async function user(name) {
  const r = await fetch(API + '/auth/register', { method: 'POST', headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ username: name + n, email: `${name}${n}@ornek.com`, password: 'gizli1234' }) });
  const cookie = r.headers.get('set-cookie').split(';')[0]; const me = await r.json();
  const call = async (method, path, body) => { const res = await fetch(API + path, { method, headers: { cookie, 'content-type': 'application/json' }, body: body && JSON.stringify(body) });
    const text = await res.text(); return { status: res.status, body: text ? JSON.parse(text) : null }; };
  return { me, cookie, call, events: [] };
}
function connect(u) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(API.replace('http', 'ws') + '/ws', { headers: { cookie: u.cookie } });
    ws.onmessage = e => { const ev = JSON.parse(e.data); u.events.push(ev); if (ev.type === 'ready') resolve(ws); };
    ws.onerror = reject; u.ws = ws;
  });
}
const got = (u, type, pred = () => true) => u.events.some(e => e.type === type && pred(e.data));
async function waitEv(u, type, pred = () => true, ms = 3000) { for (let t = 0; t < ms; t += 50) { if (got(u, type, pred)) return true; await sleep(50); } return false; }

const a = await user('wsa'), b = await user('wsb'), c = await user('wsc');
await connect(a);
ok(a.events[0]?.type === 'ready' && a.events[0].data.me.id === a.me.id, 'A bağlanınca ilk olay Ready');

const srv = (await a.call('POST', '/servers', { name: 'Canlı Sunucu' })).body;
ok(await waitEv(a, 'server_added', d => d.id === srv.id), 'A: kendi oluşturduğu sunucu için ServerAdded');
const genel = srv.channels[0].id;
const inv = (await a.call('POST', `/servers/${srv.id}/invites`, {})).body;

await connect(b); await connect(c);
await b.call('POST', `/invites/${inv.code}/accept`);
ok(await waitEv(a, 'member_joined', d => d.member.user.id === b.me.id), 'A: B katılınca MemberJoined');
ok(await waitEv(b, 'server_added', d => d.id === srv.id), 'B: katıldığı sunucu için ServerAdded');
ok(!got(c, 'member_joined'), 'C (üye değil) MemberJoined almadı');

const mem = (await a.call('GET', `/servers/${srv.id}/members`)).body;
ok(mem.find(m => m.user.id === b.me.id)?.user.presence === 'online', 'B bağlı → üye listesinde çevrimiçi');

const m1 = await b.call('POST', `/channels/${genel}/messages`, { content: '  Merhaba herkese! \n\n' });
ok(m1.status === 201 && m1.body.content === '  Merhaba herkese!', 'B mesaj gönderir (sondaki boşluklar temizlenir)', JSON.stringify(m1));
ok(await waitEv(a, 'message_created', d => d.id === m1.body.id && d.author.id === b.me.id), 'A: B\'nin mesajını anında alır');
ok(await waitEv(b, 'message_created', d => d.id === m1.body.id), 'B: kendi mesajı da gelir (diğer sekmeleri için)');
await sleep(200); ok(!got(c, 'message_created'), 'C (üye değil) mesajı almadı');
ok((await c.call('GET', `/channels/${genel}/messages`)).status === 404, 'C kanal geçmişini okuyamaz (404)');
ok((await c.call('POST', `/channels/${genel}/messages`, { content: 'x' })).status === 404, 'C mesaj gönderemez (404)');
ok((await b.call('POST', `/channels/${genel}/messages`, { content: '   \n ' })).status === 400, 'Boş mesaj reddedilir');

const nonce = crypto.randomUUID();
const d1 = await b.call('POST', `/channels/${genel}/messages`, { content: 'tekrar deneme', nonce });
const d2 = await b.call('POST', `/channels/${genel}/messages`, { content: 'tekrar deneme', nonce });
ok(d1.body.id === d2.body.id && d2.status === 200, 'Aynı nonce ile ikinci gönderim yeni mesaj oluşturmaz');

for (let i = 0; i < 60; i++) await a.call('POST', `/channels/${genel}/messages`, { content: `mesaj ${i}` });
const page1 = (await a.call('GET', `/channels/${genel}/messages`)).body;
ok(page1.length === 50 && page1.at(-1).content === 'mesaj 59', 'Geçmiş: son 50 mesaj, eskiden yeniye', `${page1.length} ${page1.at(-1)?.content}`);
const page2 = (await a.call('GET', `/channels/${genel}/messages?before=${page1[0].id}`)).body;
ok(page2.length === 12 && page2[0].content === '  Merhaba herkese!' && page2.at(-1).content === 'mesaj 9', 'Geçmiş: önceki sayfa doğru (12 mesaj)', `${page2.length} ${page2[0]?.content} … ${page2.at(-1)?.content}`);

const ch = (await a.call('POST', `/servers/${srv.id}/channels`, { name: 'Yeni Kanal', kind: 'announcement' })).body;
ok(await waitEv(b, 'channel_created', d => d.id === ch.id), 'B: yeni kanal için ChannelCreated');
ok((await b.call('POST', `/channels/${ch.id}/messages`, { content: 'x' })).status === 403, 'B duyuru kanalına yazamaz (403)');
ok((await a.call('POST', `/channels/${ch.id}/messages`, { content: 'Duyuru!' })).status === 201, 'Sahip duyuru kanalına yazabilir');
await a.call('PATCH', `/channels/${ch.id}`, { topic: 'önemli' });
ok(await waitEv(b, 'channel_updated', d => d.id === ch.id && d.topic === 'önemli'), 'B: ChannelUpdated');
await a.call('DELETE', `/channels/${ch.id}`);
ok(await waitEv(b, 'channel_deleted', d => d.channel_id === ch.id), 'B: ChannelDeleted');

await b.call('PUT', '/users/me/status', { status: 'dnd', custom_status: 'Ders çalışıyorum' });
ok(await waitEv(a, 'presence_updated', d => d.user_id === b.me.id && d.presence === 'dnd' && d.custom_status === 'Ders çalışıyorum'), 'A: B rahatsız etmeyin yapınca PresenceUpdated');
ok(await waitEv(b, 'me_updated', d => d.status === 'dnd'), 'B: kendi diğer sekmeleri için MeUpdated');
await b.call('PATCH', '/users/me', { display_name: 'Bora' });
ok(await waitEv(a, 'user_updated', d => d.id === b.me.id && d.display_name === 'Bora'), 'A: B adını değiştirince UserUpdated');
await b.call('PUT', '/users/me/status', { status: 'invisible', custom_status: null });
ok(await waitEv(a, 'presence_updated', d => d.user_id === b.me.id && d.presence === 'offline'), 'A: B görünmez olunca çevrimdışı görür');
await b.call('PUT', '/users/me/status', { status: 'online', custom_status: null });

const before = a.events.length;
b.ws.close();
ok(await waitEv(a, 'presence_updated', d => d.user_id === b.me.id && d.presence === 'offline'), 'A: B bağlantıyı kapatınca çevrimdışı');
await connect(b);
ok(await waitEv(a, 'presence_updated', d => d.user_id === b.me.id && d.presence === 'online'), 'A: B yeniden bağlanınca çevrimiçi');

// İki sekme: biri kapanınca hâlâ çevrimiçi
const b2 = { ...b, events: [] }; await connect(b2);
a.events.length = 0; b2.ws.close(); await sleep(500);
ok(!got(a, 'presence_updated', d => d.user_id === b.me.id && d.presence === 'offline'), 'B\'nin iki sekmesinden biri kapanınca çevrimdışı görünmez');

await b.call('POST', `/servers/${srv.id}/leave`);
ok(await waitEv(a, 'member_left', d => d.user_id === b.me.id), 'A: B ayrılınca MemberLeft');
ok(await waitEv(b, 'server_removed', d => d.server_id === srv.id), 'B: ayrıldığı sunucu için ServerRemoved');
await a.call('DELETE', `/servers/${srv.id}`);
ok(await waitEv(a, 'server_removed', d => d.server_id === srv.id), 'A: sunucu silinince ServerRemoved');

// Çıkış: aynı oturumun tüm bağlantıları kapanır, A da çevrimdışı görür
await a.call('POST', '/servers', { name: 'x' }); // ilişki için ortak sunucu gerekmez; C ile ortak sunucu kuralım
const s2 = (await a.call('POST', '/servers', { name: 'Çıkış Testi' })).body;
const inv2 = (await a.call('POST', `/servers/${s2.id}/invites`, {})).body;
await c.call('POST', `/invites/${inv2.code}/accept`);
const c2 = { ...c, events: [] }; await connect(c2);
const closed = [c.ws, c2.ws].map(ws => new Promise(r => ws.addEventListener('close', () => r(true))));
a.events.length = 0;
await c.call('POST', '/auth/logout');
const both = await Promise.race([Promise.all(closed), sleep(3000).then(() => false)]);
ok(both, 'Çıkış yapınca aynı oturumun iki bağlantısı da kapanır');
ok(await waitEv(a, 'presence_updated', d => d.user_id === c.me.id && d.presence === 'offline'), 'A: C çıkış yapınca çevrimdışı görür');
const after = await new Promise(r => { const ws = new WebSocket(API.replace('http', 'ws') + '/ws', { headers: { cookie: c.cookie } }); ws.onopen = () => r('açıldı'); ws.onerror = () => r('reddedildi'); });
ok(after === 'reddedildi', 'Çıkıştan sonra eski çerezle WebSocket açılamaz', after);

for (const u of [a, b]) u.ws?.close();
console.log(fails ? `\n${fails} test başarısız` : '\nHepsi geçti');
process.exit(fails ? 1 : 0);
