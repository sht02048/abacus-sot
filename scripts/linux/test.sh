#!/bin/sh
# test.sh — Debian 12 x86-64 컨테이너에서 rust/ 를 Rust 1.97.1 로 빌드하고 fixture 전체를 돌린다.
# 저장소 루트를 /work 로 마운트하므로 rust/target/release/abacus 가 Linux 바이너리로 남는다(제출 파일).
#
# 사용 예(저장소 어디서든):
#   scripts/linux/test.sh
# 환경 변수: ABACUS_CONTEXT(기본 colima-abacus), ABACUS_RUST_IMAGE(기본 abacus-rust:debian12)
# 이미지가 없으면 scripts/linux/Dockerfile.rust 로 먼저 만든다(rustup 내려받기에 네트워크 필요).
set -eu
PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
CTX="${ABACUS_CONTEXT:-colima-abacus}"
IMG="${ABACUS_RUST_IMAGE:-abacus-rust:debian12}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

if ! docker --context "$CTX" image inspect "$IMG" >/dev/null 2>&1; then
  docker --context "$CTX" build --platform linux/amd64 -t "$IMG" \
    -f "$ROOT/scripts/linux/Dockerfile.rust" "$ROOT/scripts/linux"
fi

docker --context "$CTX" run --rm -i --platform linux/amd64 \
  -v "$ROOT":/work -w /work/rust "$IMG" sh -c '
    set -e
    rustc --version
    cargo build --release --locked
    file target/release/abacus
    FX_LIST=1 cargo test --release --locked --test fixtures -- --nocapture 2>&1 \
      | grep -E "^(_smoke|cli|journal|numbers|reports|total|failed)"
  '
echo "HEAD: $(git -C "$ROOT" rev-parse HEAD)"
