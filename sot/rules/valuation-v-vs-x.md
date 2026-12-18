---
type: rule
title: -V 는 한 단계, -X 는 여러 단계
description: 가격의 목표가 된 commodity 는 -V 에서 안 바뀐다. -X 는 가장 신선한 경로로 바꾼다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers, reports]
---

`P` 가격과 `@` cost 는 가격 쪽 commodity 에 PRIMARY 표시를 붙인다. `-V` 는 PRIMARY·nomarket 이 아닌 commodity 만 아무 이웃으로 한 단계 바꾼다. `-X C` 는 가격 그래프에서 C 까지 여러 단계 경로를 찾는다. 이 차이를 하나의 "환산" 함수로 합치면 둘 중 하나가 틀린다.

## 함정

- -X 경로 거리는 경로에서 가장 오래된 가격의 나이(max 결합)이고, 역방향 가격은 역수로 쓴다.
- 경로가 없으면 원래 금액을 그대로 둔다. `-X A,B` 처럼 목록이면 목록 안 commodity 는 그대로 둔다.
- lot 가격이 있는 금액은 lot 가격의 commodity 를 대상으로 삼는다.
- 보고서 식의 `now`·`today`·`value_date`(계정 문맥)는 실제 시각이 아니라 terminus 다. `-e D` 면 D 전날이라 `bal -V -e` 는 그때 가격으로 바꾼다.
- register 의 `-V`/`-X` 는 거래 사이와 terminus 까지의 가격 변동을 `Commodities revalued` 거래의 `<Revalued>` posting 으로 넣는다. 중간 가격 날짜는 running total 에 든 통화(바꾼 뒤 통화)의 가격 날짜다.

## 강제 수단

- fixture: [value-primary](../../rust/tests/fixtures/numbers/value-primary/) — `-V` 미변환(PRIMARY)
- fixture: [value-primary-one-hop](../../rust/tests/fixtures/numbers/value-primary-one-hop/) — `-V` 한 단계 정지
- fixture: [value-primary-target](../../rust/tests/fixtures/numbers/value-primary-target/) — 가격 대상 commodity 는 `-V` 에서 안 바뀜
- fixture: [exchange-multihop](../../rust/tests/fixtures/numbers/exchange-multihop/) — 여러 단계 `-X`
- fixture: [exchange-no-path](../../rust/tests/fixtures/numbers/exchange-no-path/) — 경로 없는 `-X`
- fixture: [exchange-list](../../rust/tests/fixtures/numbers/exchange-list/) — `-X` 목록
- fixture: [price-as-of-end](../../rust/tests/fixtures/numbers/price-as-of-end/) — `-e` 의 terminus 로 평가
- fixture: [register-revalued](../../rust/tests/fixtures/numbers/register-revalued/) — `<Adjustment>` 와 terminus 의 `<Revalued>`

## 근거

- [src/amount.cc:1221-1302](../../src/amount.cc#L1221) — value(): PRIMARY/NOMARKET 조건
- [src/commodity.cc:40-54](../../src/commodity.cc#L40) — 가격 쪽 PRIMARY
- [src/history.cc:410-467](../../src/history.cc#L410) — 아무 이웃 탐색
- [src/history.cc:471-584](../../src/history.cc#L471) — Dijkstra
- [src/report.cc:881-941](../../src/report.cc#L881) — fn_market, lot 가격 대체
- [src/report.h:302-303](../../src/report.h#L302) — fn_now/fn_today 는 terminus
- [src/filters.cc:1166-1330](../../src/filters.cc#L1166) — changed_value_posts 의 revaluation
