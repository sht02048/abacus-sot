---
type: rule
title: 금액 출력 모양
description: 부호는 접두 기호 뒤, 표시상 0 이면 commodity 없이 0, 따옴표는 print 에서만.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers, reports]
---

금액 문자열 모양에는 놓치기 쉬운 규칙이 여럿 있다. 접두 기호 commodity 의 음수는 기호 → 부호 → 숫자 순이다. 표시 자릿수에서 0 이 되는 금액은 commodity 없이 `0` 으로 찍는다. 따옴표가 필요한 기호는 print 에서만 따옴표를 붙인다.

## 함정

- 기호 없는 수는 뒤쪽 0 을 지운다. commodity 가 있으면 commodity 자릿수까지 남긴다.
- 기호 예약어(and/or/not/if/else/true/false/div)는 commodity 가 될 수 없다.
- `0` 을 찍는 정확한 코드 위치는 찾지 못했다. 실행 결과(fixture)를 정본으로 둔다.

## 강제 수단

- fixture: [negative-prefix](../../rust/tests/fixtures/numbers/negative-prefix/) — 접두 기호 음수 금액의 register
- fixture: [display-zero](../../rust/tests/fixtures/numbers/display-zero/) — 표시상 0 인 `eval` 결과
- fixture: [display-zero-total](../../rust/tests/fixtures/numbers/display-zero-total/) — 합계가 0 인 balance
- fixture: [quoted-symbol](../../rust/tests/fixtures/numbers/quoted-symbol/) — 따옴표 기호의 print
- fixture: [quoted-symbol-bal](../../rust/tests/fixtures/numbers/quoted-symbol-bal/) — 따옴표 기호의 balance

## 근거

- [src/amount.cc:1979-2033](../../src/amount.cc#L1979) — 금액 출력
- [src/commodity.cc:299-358](../../src/commodity.cc#L299) — 금지 문자와 예약어
- [src/commodity.cc:425-435](../../src/commodity.cc#L425) — 따옴표 생략 조건
- [src/pool.cc:60-73](../../src/pool.cc#L60) — qualified_symbol
