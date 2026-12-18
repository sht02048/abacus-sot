#!/usr/bin/env bash
# 해커톤 규칙 검사. 실패한 검사가 하나라도 있으면 exit 1.
#   no-c-linkage       rust/ 에 C/C++ 연결 수단이 없는지 (sot/rules/rust-cargo-project.md)
#   original-unchanged 원본(src lib doc cmake CMakeLists.txt)이 HEAD 와 같은지 (sot/rules/original-read-only.md)
#   cargo-build        rust/Cargo.toml 이 있으면 cargo build --release --locked (sot/rules/rust-cargo-project.md)
set -u
cd "$(dirname "$0")/.." || exit 1
export PATH="$HOME/.cargo/bin:$PATH"

fail=0
ok()  { printf 'ok    %s\n' "$1"; }
bad() { printf 'FAIL  %s: %s\n' "$1" "$2"; fail=1; }
skip(){ printf 'skip  %s: %s\n' "$1" "$2"; }

# (a) no-c-linkage
if [ -d rust ]; then
  found=""
  f=$(find rust -path rust/target -prune -o -type f -name build.rs -print)
  [ -n "$f" ] && found="$found build.rs:[$f]"
  f=$(find rust -path rust/target -prune -o -type f \( -name '*.c' -o -name '*.cc' -o -name '*.cpp' -o -name '*.h' \) -print)
  [ -n "$f" ] && found="$found c-sources:[$f]"
  f=$(grep -rlE 'extern[[:space:]]+"C"' --include='*.rs' rust 2>/dev/null | grep -v '^rust/target/')
  [ -n "$f" ] && found="$found extern-C:[$f]"
  f=$(find rust -path rust/target -prune -o -type f -name Cargo.toml -print0 \
      | xargs -0 grep -lE '^[[:space:]]*(cc|cmake|bindgen)[[:space:]]*(=|\.)|"(cc|cmake|bindgen)"' 2>/dev/null)
  [ -n "$f" ] && found="$found build-crates:[$f]"
  if [ -n "$found" ]; then bad no-c-linkage "$found"; else ok no-c-linkage; fi
else
  skip no-c-linkage "rust/ 없음"
fi

# (b) original-unchanged
if git diff --quiet HEAD -- src lib doc cmake CMakeLists.txt; then
  ok original-unchanged
else
  bad original-unchanged "$(git diff --name-only HEAD -- src lib doc cmake CMakeLists.txt | tr '\n' ' ')"
fi

# (c) cargo-build
if [ -f rust/Cargo.toml ]; then
  if (cd rust && cargo build --release --locked); then ok cargo-build; else bad cargo-build "cargo build 실패"; fi
else
  skip cargo-build "rust/Cargo.toml 없음"
fi

exit $fail
