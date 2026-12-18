---
type: rule
title: 값 뺄셈은 simplify 하고 정수 − 금액은 통화를 잃는다
description: 값 뺄셈은 끝에 실제 0 → 정수 0, 한 통화 balance → amount 로 줄이고, 정수 − 통화 금액은 통화 없는 금액이 된다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T23:40:00+09:00 }
tags: [numbers, reports]
---

값(value) 뺄셈은 덧셈과 달리 끝에 simplify 한다. 결과가 실제 0 이면 정수 0, 통화가 하나 남은 balance 면 amount 가 된다. balance 에서 금액을 빼다 실제 0 이 된 통화 항목은 지운다(더하기는 0 항목을 남긴다). 정수에서 통화 금액을 빼면 balance 로 바꾸지 않고 금액끼리 빼므로 결과는 통화 없는 금액이다.

## 함정

- register 의 `<Adjustment>` 는 `표시 반올림 합계 − 직전 합계` 가 0 이 아닐 때 생긴다. 정수 0 − `$-0.004` 는 통화 없는 `0.004` 라 0 이 아니고, 자릿수 0 으로 찍혀 금액 `0` 인 `<Adjustment>` 줄이 나온다(`reg -B`).
- `-E` running total 에서 상쇄된 통화(`₩0`)는 표시 전 `scrub` 의 unreduce 가 balance 를 덧셈으로 다시 만들며 빠진다. balance 보고서의 `-E` 는 `scrub` 이 계정 posting 의 통화마다 0 을 다시 넣는다.

## 강제 수단

- fixture: [register-adjustment](../../rust/tests/fixtures/numbers/register-adjustment/) — balance − amount 의 0 항목 제거가 `<Adjustment>` 를 만든다
- fixture: [multi-commodity-empty](../../rust/tests/fixtures/reports/multi-commodity-empty/) — balance `-E` 의 통화별 0

## 근거

- [src/value.cc:618-770](../../src/value.cc#L618) — operator-= 와 in_place_simplify 호출
- [src/value.cc:361-381](../../src/value.cc#L361) — in_place_simplify
- [src/balance.cc:126-142](../../src/balance.cc#L126) — balance −= amount 의 0 항목 삭제
- [src/balance.h:364-372](../../src/balance.h#L364) — unreduce 를 덧셈으로 다시 만듦
- [src/filters.cc:776-870](../../src/filters.cc#L776) — output_rounding
