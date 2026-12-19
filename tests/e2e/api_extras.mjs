// Sabitleme, kayıtlı mesajlar, arama, anket, iletme, gruplar ve bağlantı önizlemesi. API + WebSocket testi.
import { connect, finish, got, ok, ready, sleep, user, waitEv } from './api.mjs';
await ready();
// a, b, c arkadaş değil; a-b ve a-c arkadaş yapılır. d yabancı.
const [a, b, c, d] = [await user('x_a'), await user('x_b'), await user('x_c'), await user('x_d')];
for (const u of [a, b, c, d]) await connect(u);
const status = async (p, want, name) => { const r = await p; ok(r.status === want, `${name} → ${want}`, r); return r.body; };
const say = async (u, where, content, extra = {}) => (await u.call('POST', `/channels/${where}/messages`, { content, ...extra })).body;
const befriend = async (x, y) => { await x.call('PUT', `/friends/${y.id}`); await y.call('PUT', `/friends/${x.id}`); };
await befriend(a, b); await befriend(a, c);

const srv = (await a.call('POST', '/servers', { name: 'Ekstra Testi' })).body, S = srv.id, general = srv.channels[0].id;
const { code } = (await a.call('POST', `/servers/${S}/invites`, {})).body;
await b.call('POST', `/invites/${code}/accept`);
const secret = (await a.call('POST', `/servers/${S}/channels`, { name: 'gizli', kind: 'text', is_private: true })).body.id;

// ---- Sabitleme ----
const m1 = await say(a, general, 'Toplantı yarın saat 14:00 https://127.0.0.1/ http://localhost:3000/');
ok(m1.pinned === false && m1.forwarded === false && m1.poll === null && m1.previews.length === 0, 'Yeni mesajın ek alanları boş', m1);
await status(b.call('PUT', `/messages/${m1.id}/pin`), 403, 'İzinsiz üye sabitleyemez');
ok((await status(a.call('PUT', `/messages/${m1.id}/pin`), 200, 'Sahip sabitler')).pinned, 'Sabitlendi işareti');
ok(await waitEv(b, 'message_updated', x => x.id === m1.id && x.pinned), 'Sabitleme herkese gider');
ok((await status(b.call('GET', `/channels/${general}/pins`), 200, 'Sabitlenenler')).map(m => m.id).join() === m1.id, 'Listede');
await status(d.call('GET', `/channels/${general}/pins`), 404, 'Yabancı sabitlenenleri göremez');
await a.call('DELETE', `/messages/${m1.id}/pin`);
ok((await b.call('GET', `/channels/${general}/pins`)).body.length === 0, 'Sabitleme kaldırılır');

// ---- Kayıtlı mesajlar ----
const hidden = await say(a, secret, 'gizli toplantı notu');
await status(b.call('PUT', `/bookmarks/${m1.id}`), 204, 'Mesaj kaydedilir');
ok(await waitEv(b, 'bookmark_updated', x => x.message_id === m1.id && x.saved), 'Kaydetme diğer sekmelere gider');
ok(!got(a, 'bookmark_updated'), 'Başkası ne kaydettiğimi bilmez');
await status(b.call('PUT', `/bookmarks/${hidden.id}`), 404, 'Göremediği mesajı kaydedemez');
ok((await b.call('GET', '/bookmarks')).body.map(m => m.id).join() === m1.id, 'Kayıtlılar listesi');
ok((await a.call('GET', '/bookmarks')).body.length === 0, 'Liste kişiye özel');
await status(b.call('DELETE', `/bookmarks/${m1.id}`), 204, 'Kayıt kaldırılır');
ok((await b.call('GET', '/bookmarks')).body.length === 0, 'Kayıt kalktı');

// ---- Arama ----
const search = async (u, q) => (await u.call('GET', `/search?${new URLSearchParams(q)}`)).body;
const m2 = await say(b, general, 'İzmir için ISPARTA gülü aldım');
const ids = list => list.map(m => m.id);
ok(ids(await search(b, { q: 'TOPLANTI' })).join() === m1.id, 'Büyük I ile arama ı’yı bulur; gizli kanal gelmez');
ok(ids(await search(a, { q: 'toplanti' })).join() === [hidden.id, m1.id].join(), 'Sahip gizli kanalı da arar, yeni önce');
ok(ids(await search(b, { q: 'ısp izmir' })).join() === m2.id, 'Kelime başı ve birden çok kelime');
ok((await search(b, { q: 'spart' })).length === 0, 'Kelime ortası eşleşmez');
ok(ids(await search(b, { server: S, author: b.id })).join() === m2.id, 'Kişi filtresi');
ok((await search(b, { q: 'toplantı', author: b.id })).length === 0, 'Filtreler birlikte uygulanır');
ok((await search(b, { q: 'toplantı', before: m1.created_at })).length === 0 && (await search(b, { q: 'toplantı', after: m1.created_at })).length === 1, 'Tarih filtresi');
ok((await search(b, { place: general, files: true })).length === 0, 'Dosya filtresi');
ok((await search(b, { q: "'; DROP & | ! <->" })).length === 0 && (await search(b, { q: '!!!' })).length === 0 && (await search(b, {})).length === 0, 'Özel karakter ve boş arama');
await status(b.call('GET', `/search?q=a&place=${secret}`), 404, 'Göremediği kanalda arama');
await status(d.call('GET', `/search?q=a&server=${S}`), 404, 'Üye olmadığı sunucuda arama');
ok((await search(d, { q: 'toplantı' })).length === 0, 'Yabancı hiçbir şey bulamaz');
ok(ids(await search(b, { server: S, author: a.id, cursor: m1.id })).length === 0, 'Sonraki sayfa imleci');

// ---- Mesajın çevresi ----
const many = [];
for (let i = 0; i < 70; i++) many.push((await say(b, general, `sıra ${i}`)).id);
const around = (await b.call('GET', `/channels/${general}/messages?around=${many[30]}`)).body;
ok(ids(around).join() === many.slice(5, 56).join(), 'Çevresi: 25 önce, kendisi, 25 sonra', around.length);
const after = (await b.call('GET', `/channels/${general}/messages?after=${many[55]}&limit=100`)).body;
ok(ids(after).join() === many.slice(56).join(), 'Sonrası sırayla gelir', after.length);

// ---- Anket ----
const ask = (u, content, poll) => u.call('POST', `/channels/${general}/messages`, { content, poll });
await status(ask(a, 'Tek seçenek?', { options: ['a', ' '] }), 400, 'Tek seçenekli anket');
await status(ask(a, '', { options: ['a', 'b'] }), 400, 'Sorusuz anket');
await status(ask(a, 'Süre?', { options: ['a', 'b'], hours: 0 }), 400, 'Geçersiz süre');
const poll = await status(ask(a, 'Ne yiyelim?', { options: ['Pide ', 'Lahmacun', ''], hours: 24 }), 201, 'Anket açılır');
ok(poll.poll.options.map(o => o.text).join() === 'Pide,Lahmacun' && poll.poll.closes_at && !poll.poll.multiple, 'Anket bilgisi', poll);
const vote = (u, id, options) => u.call('PUT', `/messages/${id}/vote`, { options });
await status(vote(b, poll.id, [0, 1]), 400, 'Tek seçimli ankette iki oy');
await status(vote(b, poll.id, [2]), 400, 'Olmayan seçenek');
await status(vote(d, poll.id, [0]), 404, 'Yabancı oy veremez');
await status(vote(b, m1.id, [0]), 400, 'Anket olmayan mesaja oy');
await status(vote(b, poll.id, [0]), 200, 'Oy verilir');
ok(await waitEv(a, 'poll_updated', x => x.message_id === poll.id && x.poll.options[0].votes[0] === b.id), 'Oy herkese anında gider');
const changed = await status(vote(b, poll.id, [1]), 200, 'Oy değişir');
ok(changed.options[0].votes.length === 0 && changed.options[1].votes.length === 1, 'Eski oy kalkar', changed);
ok((await status(vote(b, poll.id, []), 200, 'Oy geri alınır')).options.every(o => !o.votes.length), 'Oy kalmadı');
const multi = (await ask(a, 'Hangi günler?', { options: ['Pzt', 'Sal', 'Çar'], multiple: true })).body;
ok((await vote(b, multi.id, [0, 2, 2])).body.options.map(o => o.votes.length).join() === '1,0,1', 'Çoklu seçim');
await status(a.call('PATCH', `/messages/${poll.id}`, { content: 'Başka soru' }), 400, 'Anket düzenlenemez');
await status(a.call('POST', `/messages/${poll.id}/forward`, { to: [general] }), 400, 'Anket iletilemez');

// ---- Gruplar ----
const group = (u, name, people) => u.call('POST', '/groups', { name, user_ids: people.map(p => p.id) });
await status(group(a, 'Yabancılı', [b, d]), 403, 'Arkadaş olmayan eklenemez');
await status(group(a, 'Boş', []), 400, 'Kimsesiz grup');
const g = await status(group(a, ' Proje ', [b]), 201, 'Grup kurulur');
ok(g.kind === 'group_dm' && g.name === 'Proje' && g.owner_id === a.id && g.members.map(m => m.id).join() === b.id, 'Grup bilgisi', g);
ok(await waitEv(b, 'conversation_updated', x => x.id === g.id), 'Grup diğer üyede görünür');
await say(a, g.id, 'gruptan selam');
await sleep(100);
await status(c.call('GET', `/channels/${g.id}/messages`), 404, 'Üye olmayan gruba giremez');
await status(b.call('PUT', `/groups/${g.id}/members/${c.id}`), 403, 'Üye kendi arkadaşı olmayanı ekleyemez');
await status(a.call('PUT', `/groups/${g.id}/members/${c.id}`), 200, 'Arkadaş gruba eklenir');
ok(await waitEv(c, 'conversation_updated', x => x.id === g.id && x.members.length === 2), 'Eklenen kişi grubu görür');
ok(!(await c.call('GET', '/unread')).body.some(u => u.channel_id === g.id), 'Eski mesajlar okunmamış sayılmaz');
await say(b, g.id, 'hoş geldin @herkes');
ok(await waitEv(c, 'message_created', x => x.channel_id === g.id), 'Yeni üyeye mesaj gider');
ok((await c.call('GET', '/unread')).body.find(u => u.channel_id === g.id)?.count === 1, 'Yeni mesaj okunmamış sayılır');
ok((await status(b.call('PATCH', `/groups/${g.id}`, { name: 'Rust Projesi' }), 200, 'Üye adı değiştirir')).name === 'Rust Projesi', 'Yeni ad');
await status(b.call('DELETE', `/groups/${g.id}/members/${c.id}`), 403, 'Yönetmeyen kimseyi çıkaramaz');
await c.call('PUT', `/blocks/${b.id}`);
ok((await say(c, g.id, 'engelliyken de yazılır')).id, 'Engel grup sohbetini kapatmaz');
await status(a.call('DELETE', `/groups/${g.id}/members/${c.id}`), 204, 'Yöneten çıkarır');
ok(await waitEv(c, 'conversation_removed', x => x.conversation_id === g.id), 'Çıkarılan haber alır');
await status(c.call('GET', `/channels/${g.id}/messages`), 404, 'Çıkarılan artık okuyamaz');
await status(a.call('DELETE', `/groups/${g.id}/members/${a.id}`), 204, 'Yöneten ayrılır');
const left = (await b.call('GET', '/conversations')).body.find(x => x.id === g.id);
ok(left?.owner_id === b.id && left.members.length === 0, 'Yönetim kalan üyeye geçer', left);
await status(b.call('DELETE', `/groups/${g.id}/members/${b.id}`), 204, 'Son üye de ayrılır');
ok(!(await b.call('GET', '/conversations')).body.some(x => x.id === g.id), 'Grup silinir');
const dm = (await a.call('POST', '/conversations', { user_id: b.id })).body;
await status(a.call('PATCH', `/groups/${dm.id}`, { name: 'x' }), 404, 'Birebir sohbet grup değildir');

// ---- İletme ----
const up = await fetch('http://localhost:3000/api/attachments?name=not.txt', { method: 'POST', headers: { cookie: a.cookie, 'content-type': 'text/plain' }, body: 'dosya içeriği' }).then(r => r.json());
const src = await say(a, general, 'bunu ilet @x_b', { attachments: [up.id] });
const fwd = await status(a.call('POST', `/messages/${src.id}/forward`, { to: [dm.id, secret] }), 201, 'Mesaj iki yere iletilir');
ok(fwd.length === 2 && fwd.every(m => m.forwarded && m.content === src.content && m.attachments.length === 1 && m.attachments[0].id !== up.id), 'Metin ve dosya kopyalanır', fwd);
ok(fwd.every(m => m.mentions.length === 0), 'İletilen anma haber vermez');
await a.call('DELETE', `/messages/${src.id}`);
const toDm = fwd.find(m => m.channel_id === dm.id);
const file = await fetch(`http://localhost:3000/api/attachments/${toDm.attachments[0].id}`, { headers: { cookie: b.cookie } });
ok(file.status === 200 && await file.text() === 'dosya içeriği', 'Asıl mesaj silinse de kopya durur');
await status(b.call('POST', `/messages/${hidden.id}/forward`, { to: [general] }), 404, 'Göremediği mesajı iletemez');
await status(b.call('POST', `/messages/${toDm.id}/forward`, { to: [general, secret] }), 404, 'Göremediği yere iletemez');
ok(!(await b.call('GET', `/channels/${general}/messages`)).body.some(m => m.forwarded), 'Biri olmazsa hiçbirine gitmez');
await status(b.call('POST', `/messages/${toDm.id}/forward`, { to: [] }), 400, 'Hedefsiz iletme');

// ---- Bağlantı önizlemesi ----
await sleep(1500);
ok((await b.call('GET', `/channels/${general}/messages?around=${m1.id}`)).body.find(m => m.id === m1.id).previews.length === 0, 'Yerel ağ adreslerinin önizlemesi alınmaz');
const online = await fetch('https://example.com').then(r => r.ok, () => false);
if (online) {
  const link = await say(a, general, 'bak: https://example.com');
  ok(await waitEv(b, 'message_updated', x => x.id === link.id && x.previews[0]?.title === 'Example Domain', 9000), 'Önizleme sonradan gelir');
  const edited = (await a.call('PATCH', `/messages/${link.id}`, { content: 'bağlantı kalktı' })).body;
  await sleep(500);
  ok((await b.call('GET', `/channels/${general}/messages?around=${edited.id}`)).body.find(m => m.id === edited.id).previews.length === 0, 'Bağlantı silinince önizleme kalkar');
} else console.log('- internet yok: önizleme sınanmadı');
finish();
