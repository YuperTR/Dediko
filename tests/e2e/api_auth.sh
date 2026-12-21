#!/usr/bin/env bash
FIX="$(cd "$(dirname "$0")" && pwd)/fixtures"; cd "${OUT:-$(mktemp -d)}"
A=${API:-localhost:3000/api}; U="test$RANDOM"; UP=${U^^}
rm -f j1 j2
t(){ printf "\n## %s\n" "$1"; shift; curl -s -w "  [%{http_code}]" "$@"; }
J=(-H "Content-Type: application/json")
t "kayıt" -c j1 "${J[@]}" $A/auth/register -d "{\"username\":\"$U\",\"email\":\"$U@ornek.com\",\"password\":\"gizli1234\"}"
t "aynı kullanıcı adı (büyük harf)" "${J[@]}" $A/auth/register -d "{\"username\":\"$UP\",\"email\":\"x$U@ornek.com\",\"password\":\"gizli1234\"}"
t "geçersiz e-posta" "${J[@]}" $A/auth/register -d '{"username":"abcde","email":"yok","password":"gizli1234"}'
t "kısa şifre" "${J[@]}" $A/auth/register -d '{"username":"abcde","email":"a@b.co","password":"123"}'
t "me (oturumsuz)" $A/users/me
t "me" -b j1 $A/users/me
t "profil" -b j1 "${J[@]}" -X PATCH $A/users/me -d '{"display_name":"  Test Kullanıcı ","about":"Merhaba"}'
t "durum" -b j1 "${J[@]}" -X PUT $A/users/me/status -d '{"status":"dnd","custom_status":"Toplantıda"}'
t "ayarlar" -b j1 "${J[@]}" -X PATCH $A/users/me/settings -d '{"layout":"chat","theme":"light","show_typing":true}'
t "ayar: geçersiz font" -b j1 "${J[@]}" -X PATCH $A/users/me/settings -d '{"font_scale":3}'
t "avatar" -b j1 -X PUT -H "Content-Type: image/png" --data-binary @$FIX/a.png $A/users/me/avatar -o /dev/null
t "sahte avatar" -b j1 -X PUT -H "Content-Type: image/png" --data-binary @$FIX/fake.png $A/users/me/avatar
ME=$(curl -s -b j1 $A/users/me); AV=$(echo "$ME" | python3 -c "import json,sys;print(json.load(sys.stdin)['avatar_url'])"); ID=$(echo "$ME" | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")
t "avatar dosyası $AV" -o /dev/null ${A%/api}$AV
t "görünmez yap" -b j1 "${J[@]}" -X PUT $A/users/me/status -d '{"status":"invisible","custom_status":null}' -o /dev/null
t "public profil (presence offline olmalı)" -b j1 $A/users/$ID
t "çıkış" -b j1 -c j1 -X POST $A/auth/logout
t "me (çıkıştan sonra)" -b j1 $A/users/me
t "yanlış şifre" "${J[@]}" $A/auth/login -d "{\"login\":\"$U\",\"password\":\"yanlis1234\"}"
t "e-posta ile giriş (büyük harf)" -c j2 "${J[@]}" $A/auth/login -d "{\"login\":\"$UP@ORNEK.COM\",\"password\":\"gizli1234\"}" -o /dev/null
t "me (yeni oturum)" -b j2 $A/users/me -o /dev/null
printf "\n## çerez: "; grep -c "#HttpOnly_localhost.*dediko_session" j2
