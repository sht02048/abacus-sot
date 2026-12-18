---
type: rule
title: 결과물의 위치와 빌드
description: 결과물을 어디에 두고 어떻게 빌드하는지에 관한 과제 조건.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: []
---

결과물을 어디에 두고 어떻게 빌드하는지에 관한 과제 조건. 조건 문장은 아래 원문 줄이 정본이다.

## 강제 수단

- scripts/check.sh (cargo-build) — `rust/Cargo.toml` 이 있으면 `cargo build --release --locked`.
- scripts/check.sh (no-c-linkage) — `rust/` 에 build.rs, C/C++ 소스·헤더, `extern "C"`, cc/cmake/bindgen crate 가 있으면 실패.

## 근거

- [README.md 9행](../../README.md#L9)
- [AGENTS.md 19행](../../AGENTS.md#L19)
