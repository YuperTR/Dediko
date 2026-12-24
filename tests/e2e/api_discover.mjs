// Keşfet ve çıkartmalar: herkese açık sunucu listesi, arama, davetsiz katılma, yasak; çıkartma gönderme kuralları.
import { user, ok, finish, ready, connect, waitEv } from './api.mjs';
await ready();
const a = await user('disa'), b = await user('disb'), c = await user('disc');
const tag = Math.random().toString(36).slice(2, 8);
const mk = async name => (await a.call('POST', '/servers', { name })).body;
const big = await mk(`Keşif Kulübü ${tag}`), small = await mk(`Sessiz Oda ${tag}`), hidden = await mk(`Gizli ${tag}`);
const find = async (u, q = tag) => (await u.call('GET', `/discover?q=${encodeURIComponent(q)}`)).body;

ok((await find(b)).length === 0, 'Herkese açık olmayan sunucu listede yok');
let r = await a.call('PATCH', `/servers/${big.id}`, { is_public: true, description: `  Rust ve oyun ${tag} sohbetleri  ` });
ok(r.status === 200 && r.body.is_public && r.body.description === `Rust ve oyun ${tag} sohbetleri`, 'Sunucu herkese açılır, tanıtım kırpılır', r.body);
const log = (await a.call('GET', `/servers/${big.id}/audit`)).body[0];
ok(log.action === 'server_updated' && log.extra === 'public,description', 'Değişen alanlar kayda geçer', log);
await a.call('PATCH', `/servers/${small.id}`, { is_public: true });
ok((await a.call('PATCH', `/servers/${small.id}`, { description: 'x'.repeat(301) })).status === 400, '300 karakterden uzun tanıtım reddedilir');
ok([403, 404].includes((await b.call('PATCH', `/servers/${big.id}`, { is_public: false })).status), 'Yönetemeyen herkese açamaz/kapatamaz');

const inv = (await a.call('POST', `/servers/${big.id}/invites`, {})).body;
await c.call('POST', `/invites/${inv.code}/accept`);
let list = await find(b);
ok(list.length === 2 && list[0].server.id === big.id && list[0].member_count === 2 && list[1].member_count === 1, 'Kalabalık olan önce, üye sayısıyla', list);
ok(list.every(s => !s.joined) && (await find(c))[0].joined, 'Üyelik bilgisi kişiye göre');
ok((await find(b, `oyun ${tag}`)).map(s => s.server.id).join() === big.id, 'Tanıtımda da aranır');
ok((await find(b, 'keşif KULÜBÜ ' + tag)).length === 1, 'Ad aramasında büyük/küçük harf önemsiz');
ok((await find(b, `%${tag}`)).length === 0 && (await find(b, '_')).every(s => s.server.name.includes('_')), '% ve _ düz karakter sayılır');

await connect(a);
r = await b.call('POST', `/servers/${big.id}/join`);
ok(r.status === 200 && r.body.id === big.id && r.body.channels.length > 0, 'Herkese açık sunucuya davetsiz katılınır', r.body);
ok(await waitEv(a, 'member_joined', d => d.server_id === big.id && d.member.user.id === b.id), 'Üyelere katılım haberi gider');
ok((await b.call('POST', `/servers/${big.id}/join`)).status === 200 && (await find(b))[0].member_count === 3, 'İkinci kez katılmak bir şey değiştirmez');
ok((await b.call('POST', `/servers/${hidden.id}/join`)).status === 404, 'Herkese açık olmayana davetsiz katılınamaz');
await a.call('PUT', `/servers/${small.id}/bans/${c.id}`, { reason: '' });
ok((await c.call('POST', `/servers/${small.id}/join`)).status === 403 && !(await find(c)).some(s => s.server.id === small.id), 'Yasaklı kişi katılamaz ve listede görmez');
await a.call('PATCH', `/servers/${small.id}`, { is_public: false });
ok(!(await find(b)).some(s => s.server.id === small.id), 'Kapatılan sunucu listeden çıkar');

// Çıkartmalar
const ch = big.channels[0].id;
const send = (u, body) => u.call('POST', `/channels/${ch}/messages`, body);
r = await send(b, { content: '', sticker: 'selam' });
ok(r.status === 201 && r.body.sticker === 'selam' && r.body.content === '', 'Çıkartma gönderilir', r.body);
const st = r.body;
ok((await send(b, { content: '', sticker: 'yok-boyle' })).status === 400, 'Bilinmeyen çıkartma reddedilir');
ok((await send(b, { content: 'merhaba', sticker: 'kalp' })).status === 400, 'Çıkartma metinle birlikte gönderilemez');
ok((await send(b, { content: 'Ne dersiniz?', poll: { options: ['a', 'b'] }, sticker: 'kalp' })).status === 400, 'Anketle birlikte gönderilemez');
ok((await b.call('PATCH', `/messages/${st.id}`, { content: 'değişti' })).status === 400, 'Çıkartma düzenlenemez');
r = await send(c, { content: 'güzelmiş', reply_to: st.id });
ok(r.status === 201 && r.body.reply.summary === 'Çıkartma: Selam', 'Çıkartmaya yanıtta özet adı', r.body.reply);
const hist = (await a.call('GET', `/channels/${ch}/messages`)).body;
ok(hist.some(m => m.id === st.id && m.sticker === 'selam'), 'Geçmişte çıkartma görünür');
const dm = (await b.call('POST', '/conversations', { user_id: c.id })).body;
r = await b.call('POST', `/messages/${st.id}/forward`, { to: [dm.id] });
const fw = (await c.call('GET', `/channels/${dm.id}/messages`)).body.at(-1);
ok(fw?.sticker === 'selam' && fw.forwarded, 'Çıkartma iletilebilir', fw);
ok((await c.call('GET', '/conversations')).body.find(x => x.id === dm.id)?.last_message?.sticker === 'selam', 'Sohbet listesindeki son mesajda çıkartma var');
await a.call('PUT', `/servers/${big.id}/automod`, { words: [], block_links: false, spam: true, max_mentions: null });
ok((await send(c, { content: '', sticker: 'kalp' })).status === 201 && (await send(c, { content: '', sticker: 'kalp' })).status === 201, 'Boş metinli çıkartmalar tekrar sayılmaz');
finish();
