#!/usr/bin/env bash
# Bütün uçtan uca testleri çalıştırır. Önce veritabanı, sunucu ve arayüz açık olmalı.
#   tests/e2e/run.sh             hepsi
#   tests/e2e/run.sh --restart   ayrıca çalışan sunucuyu kapatıp açarak yeniden bağlanmayı dener
cd "$(dirname "$0")" || exit 1
export OUT="$PWD/out"
rm -rf "$OUT"; mkdir -p "$OUT"
[ "$1" = "--restart" ] && export RESTART_SERVER=1

export API=${API:-http://localhost:3000/api} APP=${APP:-http://localhost:8080}
curl -sf "$API/health" >/dev/null || { echo "Sunucu çalışmıyor ($API)"; exit 1; }
curl -sf "$APP" >/dev/null || { echo "Arayüz çalışmıyor ($APP)"; exit 1; }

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

one() { timeout 300 node "$1.mjs" "$OUT" >"$OUT/$1.log" 2>&1; }
# API testleri birbirinden bağımsızdır, hepsi birden çalışır.
all() { # testler
  local pids=() t i=0
  for t in "$@"; do one "$t" & pids+=($!); sleep .1; done
  for t in "$@"; do wait "${pids[$i]}"; report "$t" $?; i=$((i + 1)); done
}
all api_ws api_social api_messages api_threads api_roles api_extras api_settings api_calls api_voice api_audit api_discover api_admin api_rooms api_room_mod api_account

# Arayüz testleri dörderli gruplar halinde; her biri kendi tarayıcı portunu kullanır.
all4() {
  local pids=() t i=0
  for t in "$@"; do CDP_PORT=$((9340 + i)) one "$t" & pids+=($!); i=$((i + 1)); sleep .3; done
  i=0; for t in "$@"; do wait "${pids[$i]}"; report "$t" $?; i=$((i + 1)); done
}
ui=(ui_account ui_servers ui_social ui_messages ui_threads ui_roles ui_extras ui_settings ui_calls ui_voice ui_audit ui_discover ui_admin ui_a11y ui_rooms ui_security ui_layout_server ui_layout_chat ui_layout_workspace)
for ((n = 0; n < ${#ui[@]}; n += 4)); do all4 "${ui[@]:n:4}"; done
# `--restart` sunucuyu kapattığı için tek başına.
all4 ui_realtime
rm -rf "$OUT"/chr-* 2>/dev/null
exit $failed
