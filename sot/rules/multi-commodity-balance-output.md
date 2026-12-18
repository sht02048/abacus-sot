---
type: rule
title: 여러 통화 금액 출력
description: 통화는 기호 바이트 순, 0 금액은 생략, 전부 0 이면 통화 없는 0 을 찍는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports, numbers]
---

여러 통화 금액은 통화마다 한 줄씩, 기호 문자열의 바이트 비교 순서로 찍는다. 0 인 금액은 생략하고 전부 0 이면 통화 없이 `0` 을 찍는다(`-E` 가 아닐 때). 줄 배치는 보고서마다 다르다.

## 함정

- balance 보고서는 계정 이름을 마지막 금액 줄에 붙인다.
- register 는 금액이 여러 줄이면 total 열이 금액의 마지막 줄부터 시작한다.
- 금액이 열보다 넓으면 balance 보고서만 모든 줄을 같이 넓힌다(FIT_TO_WIDEST).
- annotation 없는 lot 이 먼저 온다. `-E` 면 0 도 통화와 함께 찍는다.

## 강제 수단

- fixture: [multi-commodity](../../rust/tests/fixtures/reports/multi-commodity/) — 3통화 balance·register, 전부 0 합계, `-E`. 변형 `multi-commodity-*` 3개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/balance.cc:422-470](../../src/balance.cc#L422) — sorted_amounts
- [src/balance.cc:515-555](../../src/balance.cc#L515) — 0 생략과 0 출력
- [src/balance.cc:580-618](../../src/balance.cc#L580) — 출력과 FIT_TO_WIDEST
- [src/commodity.cc:471-494](../../src/commodity.cc#L471) — 통화 비교
