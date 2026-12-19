#!/usr/bin/env bash
# Bütün uçtan uca testleri çalıştırır. Önce veritabanı, sunucu ve arayüz açık olmalı.
#   tests/e2e/run.sh             hepsi
#   tests/e2e/run.sh --restart   ayrıca çalışan sunucuyu kapatıp açarak yeniden bağlanmayı dener
cd "$(dirname "$0")" || exit 1
export OUT="$PWD/out"
rm -rf "$OUT"; mkdir -p "$OUT"
[ "$1" = "--restart" ] && export RESTART_SERVER=1

curl -sf localhost:3000/api/health >/dev/null || { echo "Sunucu çalışmıyor (localhost:3000)"; exit 1; }
curl -sf localhost:8080 >/dev/null || { echo "Arayüz çalışmıyor (localhost:8080)"; exit 1; }

failed=0
report() { # ad, çıkış kodu
  if [ "$2" = 0 ]; then echo "✓ $1"; else echo "✗ $1 (ayrıntı: tests/e2e/out/$1.log)"; failed=1; fi
}

# Bu iki betik istekleri sırayla atar; beklenen HTTP kodlarıyla karşılaştırılır.
statuses() { # ad, beklenen kodlar
  bash "$1.sh" >"$OUT/$1.log" 2>&1
  local got; got=$(grep -oE '\[[0-9]{3}\]' "$OUT/$1.log" | tr -d '[]' | xargs)
  [ "$got" = "$2" ]; local code=$?
  [ $code = 0 ] || printf '\nbeklenen: %s\ngelen:    %s\n' "$2" "$got" >>"$OUT/$1.log"
  report "$1" $code
}
statuses api_auth "201 409 400 400 401 200 200 200 200 400 200 400 200 200 200 204 401 401 200 200"
statuses api_servers "400 200 404 201 201 201 400 404 400 200 200 200 410 403 200 204 200 200 400 204 200 404 204 404 404 404"

for t in api_ws api_social api_messages api_roles api_extras api_settings api_calls api_voice ui_account ui_servers ui_realtime ui_social ui_messages ui_roles ui_extras ui_settings ui_calls ui_voice ui_layout_server ui_layout_chat ui_layout_workspace; do
  # Önceki tarayıcı kapanırken profiline hâlâ yazıyor olabilir.
  rm -rf "$OUT/chr-e2e" 2>/dev/null || { sleep 1; rm -rf "$OUT/chr-e2e"; }
  timeout 300 node "$t.mjs" "$OUT" >"$OUT/$t.log" 2>&1
  report "$t" $?
done
rm -rf "$OUT/chr-e2e"
exit $failed
