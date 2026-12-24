#!/usr/bin/env bash
# Testler için ayrı sunucu: 3001 portu, `dediko_test` veritabanı, ayrı yükleme klasörü.
# Demo sunucusuna (3000) ve verisine dokunmaz. Son derlenen `target/debug/server`'ın kopyasını çalıştırır.
#   tests/e2e/test_server.sh         (yeniden) başlatır
#   tests/e2e/test_server.sh stop    kapatır
cd "$(dirname "$0")/../.." || exit 1
DIR=${XDG_CACHE_HOME:-$HOME/.cache}/dediko-test; BIN=$DIR/server
pkill -f "^$BIN\$"; sleep .5
[ "$1" = stop ] && exit 0
docker compose up -d --wait >/dev/null 2>&1 || { echo "Veritabanı açılamadı (docker compose up -d)"; exit 1; }
mkdir -p "$DIR/uploads"; cp target/debug/server "$BIN" || exit 1
docker exec dediko-db psql -U dediko -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname = 'dediko_test'" | grep -q 1 \
  || docker exec dediko-db createdb -U dediko dediko_test
DATABASE_URL=postgres://dediko:dediko@localhost:5432/dediko_test UPLOAD_DIR=$DIR/uploads SERVER_ADDR=127.0.0.1:3001 \
  APP_ORIGIN=http://localhost:8081 ADMIN_USERS=yonetici setsid nohup "$BIN" > "$DIR/server.log" 2>&1 < /dev/null &
for _ in $(seq 30); do curl -sf localhost:3001/api/health >/dev/null && { echo "Test sunucusu açık: http://localhost:3001"; exit 0; }; sleep .5; done
echo "Test sunucusu açılmadı, bkz. $DIR/server.log"; exit 1
