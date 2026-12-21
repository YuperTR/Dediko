#!/usr/bin/env bash
FIX="$(cd "$(dirname "$0")" && pwd)/fixtures"; cd "${OUT:-$(mktemp -d)}"; rm -f ja jb jc
A=${API:-localhost:3000/api}; R=$RANDOM; J=(-H "Content-Type: application/json")
for i in $(seq 1 60); do curl -s $A/health >/dev/null && break; sleep 2; done
t(){ local name="$1"; shift; printf "\n## %s\n" "$name"; curl -s -w "  [%{http_code}]" "$@" | cut -c1-400; }
q(){ curl -s "$@"; }  # sessiz
js(){ python3 -c "import json,sys;d=json.load(sys.stdin);print($1)"; }
for u in a b c; do q -c j$u "${J[@]}" $A/auth/register -d "{\"username\":\"${u}srv$R\",\"email\":\"${u}srv$R@ornek.com\",\"password\":\"gizli1234\"}" >/dev/null; done

SRV=$(q -b ja "${J[@]}" $A/servers -d '{"name":"  Rust Kulübü "}'); SID=$(echo "$SRV" | js "d['id']")
echo "## sunucu oluştur: $(echo "$SRV" | js "d['name'], [c['name'] for c in d['categories']], [c['name'] for c in d['channels']], d['member_count']")"
t "kısa sunucu adı" -b ja "${J[@]}" $A/servers -d '{"name":"x"}'
t "A sunucu listesi" -b ja $A/servers
t "B (üye değil) sunucuyu görüyor mu" -b jb $A/servers/$SID
CAT=$(q -b ja "${J[@]}" $A/servers/$SID/categories -d '{"name":"Projeler"}' | js "d['id']")
t "kanal: 'Genel Sohbet' → genel-sohbet" -b ja "${J[@]}" $A/servers/$SID/channels -d "{\"name\":\"Genel Sohbet\",\"kind\":\"text\",\"category_id\":\"$CAT\",\"topic\":\"Her şey\"}"
CH=$(q -b ja $A/servers/$SID | js "[c['id'] for c in d['channels'] if c['name']=='genel-sohbet'][0]")
t "sesli kanal adı olduğu gibi" -b ja "${J[@]}" $A/servers/$SID/channels -d '{"name":"Oyun Odası","kind":"voice"}'
t "duyuru kanalı" -b ja "${J[@]}" $A/servers/$SID/channels -d '{"name":"duyurular","kind":"announcement"}'
t "başka sunucunun kategorisine kanal" -b ja "${J[@]}" $A/servers/$SID/channels -d '{"name":"x","kind":"text","category_id":"00000000-0000-0000-0000-000000000000"}'
t "B kanal açmaya çalışıyor (üye değil)" -b jb "${J[@]}" $A/servers/$SID/channels -d '{"name":"hack","kind":"text"}'
t "geçersiz süre" -b ja "${J[@]}" $A/servers/$SID/invites -d '{"expires_in_hours":0}'
INV=$(q -b ja "${J[@]}" $A/servers/$SID/invites -d '{"max_uses":1,"expires_in_hours":24}' | js "d['code']"); echo "## davet kodu: $INV"
t "B davet önizleme" -b jb $A/invites/$INV
t "B davete katıl" -b jb -X POST $A/invites/$INV/accept -o /dev/null
t "B tekrar katıl (davet harcanmamalı, hata vermemeli)" -b jb -X POST $A/invites/$INV/accept -o /dev/null
t "C katıl (sınır doldu → 410)" -b jc -X POST $A/invites/$INV/accept
t "B kanal açmaya çalışıyor (üye ama sahip değil → 403)" -b jb "${J[@]}" $A/servers/$SID/channels -d '{"name":"hack","kind":"text"}'
t "üyeler" -b jb $A/servers/$SID/members
t "kanal: kategoriden çıkar, konuyu sil, yeniden adlandır" -b ja "${J[@]}" -X PATCH $A/channels/$CH -d '{"category_id":null,"topic":"","name":"Sohbet Odası"}'
t "kategoriyi sil" -b ja -X DELETE $A/categories/$CAT
echo "## kategoriler/kanallar: $(q -b ja $A/servers/$SID | js "[c['name'] for c in d['categories']], [(c['name'], c['category_id'] is not None) for c in d['channels']]")"
t "sunucu ikonu" -b ja -X PUT -H "Content-Type: image/png" --data-binary @$FIX/a.png $A/servers/$SID/icon -o /dev/null
t "sunucu adı değiştir" -b ja "${J[@]}" -X PATCH $A/servers/$SID -d '{"name":"Rust Kulübü 2026"}' -o /dev/null
t "sahip ayrılmaya çalışıyor" -b ja -X POST $A/servers/$SID/leave
t "B ayrılıyor" -b jb -X POST $A/servers/$SID/leave
t "B sunucu listesi (boş olmalı)" -b jb $A/servers
t "B sunucuyu silmeye çalışıyor" -b jb -X DELETE $A/servers/$SID
ICON=$(q -b ja $A/servers/$SID | js "d['icon_url']")
t "A sunucuyu siler" -b ja -X DELETE $A/servers/$SID
t "silinen sunucu" -b ja $A/servers/$SID
t "ikon dosyası da silindi mi" -o /dev/null ${A%/api}$ICON
t "silinen sunucunun daveti" -b jc $A/invites/$INV
echo
