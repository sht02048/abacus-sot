---
type: rule
title: 반올림 세 종류를 섞지 않는다
description: 표시(이진 half-even), roundto(10진 half-away), truncate(0 방향)는 서로 다르다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers]
---

반올림은 용도별로 세 가지다. 표시용 반올림은 값을 바꾸지 않고 keep 플래그만 끈다(실제 반올림은 출력 때 이진 half-even). roundto 계열은 정확한 10진 half-away-from-zero 이고, truncate 는 0 방향이다. 이름이 비슷해 하나로 합치면 register 조정 posting 과 lot 가격이 틀린다.

## 함정

- roundto 를 쓰는 곳: `display_rounded()`(register `<Adjustment>`), `@@`/`{{}}` per-unit 정규화, lot 근사 비교, `--round`, `-B` 의 `rounded(cost)`.
- 같은 값이라도 표시 결과와 `roundto()` 결과가 다를 수 있다(tie 에서).

## 강제 수단

- fixture: [rounding-modes](../../rust/tests/fixtures/numbers/rounding-modes/) — 같은 값에 `roundto`·표시·`unrounded` 를 적용한 `eval`
- fixture: [register-adjustment](../../rust/tests/fixtures/numbers/register-adjustment/) — 작은 cost 누계의 `<Adjustment>`
- fixture: [register-adjustment-no-rounding](../../rust/tests/fixtures/numbers/register-adjustment-no-rounding/) — `--no-rounding` 대조

## 근거

- [src/amount.cc:895-903](../../src/amount.cc#L895) — round 는 플래그만
- [src/amount.cc:955-994](../../src/amount.cc#L955) — truncate
- [src/amount.cc:1040-1079](../../src/amount.cc#L1040) — roundto half-away
- [src/amount.h:352-356](../../src/amount.h#L352) — display_rounded = roundto
- [src/filters.cc:776-869](../../src/filters.cc#L776) — register 조정 posting
