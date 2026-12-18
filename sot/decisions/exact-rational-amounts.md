---
type: decision
title: 금액은 정확한 유리수 + 표시 자릿수
description: 금액은 pure Rust 임의 정밀도 유리수로 두고 표시 자릿수 상태를 따로 둔다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers]
---

금액 값은 pure Rust 임의 정밀도 유리수(외부 crate 없이 rust/src/bigint.rs·rational.rs 에 직접 구현)로 두고, 표시 자릿수(precision)와 keep 플래그를 값과 따로 들고 다닌다. 원본은 정확한 분수에 자릿수 규칙(덧셈·뺄셈은 큰 쪽, 곱셈은 합, 나눗셈은 합+6, commodity 가 있으면 commodity 자릿수+6 으로 자름)을 붙여 쓰므로, f64 나 고정 소수로는 큰 수·긴 소수·나눗셈에서 바로 틀린다. GMP 를 감싼 crate 는 C 연결 금지 규칙 때문에 쓸 수 없다.

## 함정

- 표시 반올림은 MPFR 을 흉내 내야 해서 f64 변환으로 대신할 수 없다([표시 반올림](../rules/display-rounding-binary-half-even.md)).
- 0 나눗셈 판정은 표시 기준이 아니라 정확한 값(is_realzero) 기준이다.

## 강제 수단

- scripts/check.sh (no-c-linkage) — rust/ 에 C 연결 crate 가 들어오지 않게 막는다.
- fixture: [big-amounts](../../rust/tests/fixtures/numbers/big-amounts/) — 30자리 정수·20자리 소수
- fixture: [eval-division](../../rust/tests/fixtures/numbers/eval-division/) — 기호 없는 수와 `$` 금액의 나눗셈 자릿수

## 근거

- [src/amount.h:89](../../src/amount.h#L89) — extend_by_digits = 6
- [src/amount.cc:577-652](../../src/amount.cc#L577) — 덧셈·뺄셈 precision
- [src/amount.cc:673-721](../../src/amount.cc#L673) — 곱셈 precision
- [src/amount.cc:738-798](../../src/amount.cc#L738) — 나눗셈 precision 과 0 나눗셈
