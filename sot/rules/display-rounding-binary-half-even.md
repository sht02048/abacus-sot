---
type: rule
title: 표시 반올림은 이진 근사 후 half-even
description: 출력 반올림은 유리수를 고정밀 이진수로 바꾼 뒤 그 값을 half-even 으로 반올림한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers]
---

화면에 찍는 반올림은 10진 half-up 도 10진 half-even 도 아니다. 원본은 분자·분모를 mpfr 로 올려 정해진 비트 정밀도로 최근접 나눗셈을 한 뒤 그 이진값을 half-even 으로 찍는다. 그래서 이진으로 정확한 tie 는 짝수 쪽으로, 10진 tie 는 이진 근사가 위냐 아래냐에 따라 갈린다. Rust 는 같은 비트 정밀도를 써서 이 과정을 bigint 로 정확히 흉내 낸다.

## 함정

- 10진 반올림으로 구현하면 tie 값의 절반쯤이 틀린다.
- 기호 없는 수는 뒤쪽 0 을 지우고, commodity 가 있으면 commodity 자릿수까지 0 을 남긴다.

## 강제 수단

- fixture: [rounding-ties](../../rust/tests/fixtures/numbers/rounding-ties/) — tie 값들을 `eval` 로 찍은 표
- fixture: [rounding-cost-display](../../rust/tests/fixtures/numbers/rounding-cost-display/) — `bal -B` 의 cost 표시 반올림
- fixture: [rounding-cost-register](../../rust/tests/fixtures/numbers/rounding-cost-register/) — `reg -B` 의 cost 표시 반올림
- 단위 테스트(예정): Rust 표시 반올림 함수를 rounding-ties fixture 값과 비교.

## 근거

- [src/amount.cc:176-213](../../src/amount.cc#L176) — 비트 정밀도 계산과 mpfr 출력
- [src/amount.cc:219-235](../../src/amount.cc#L219) — zeros_prec 에 따른 뒤쪽 0 제거
