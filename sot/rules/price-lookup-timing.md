---
type: rule
title: 가격은 평가 시점 이전의 최근 값
description: 평가 시점 이전의 가장 최근 가격을 쓰고, 같은 시각 가격은 나중 것이 이긴다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers, reports]
---

가격 조회는 평가 시점 이전의 가장 최근 가격이다. 평가 시점은 기본이 `--now` 이고 `-e D` 를 주면 D 의 전날이다. 이 시점 규칙과 가격 기록 규칙이 `-V`·`-X`·`prices` 출력을 정한다.

## 함정

- 시각 없는 `P` 는 자정이고, 시각이 있으면 시각까지 비교한다. 같은 날짜·시각 `P` 는 마지막 것만 남는다.
- `@`/`@@` 거래도 그 날짜에 per-unit 가격을 기록해 `prices` 와 `-V` 에 쓰인다. fixated `{=}` lot 과 lot 소진 거래는 기록하지 않는다.
- reg `-V`/`-X` 는 posting 날짜로 평가하고 값이 바뀌면 revalued 줄을 만든다.
- commodity 를 자기 자신으로 매긴 `P` 는 오류다.
- `prices`·`pricedb` 는 가격 이력을 합성 거래로 바꿔 전체 사슬에 흘린다. commodity(기호순)마다 가격 통화별 거래 하나(날짜는 첫 가격), 계정 이름은 commodity 기호(실제 계정 트리에 생김)이고, 날짜순 stable 정렬 뒤 차례로 낸다. `--now` 뒤의 가격은 빠지고, 같은 날짜·같은 금액은 한 번만 낸다. `--limit` 에서 `cleared`·`pending`·`uncleared|pending`·`actual`·`real` 항은 뺀다.

## 강제 수단

- fixture: [price-same-time](../../rust/tests/fixtures/numbers/price-same-time/) — 같은 시각 중복 `P` 의 `prices`
- fixture: [price-with-time](../../rust/tests/fixtures/numbers/price-with-time/) — 날짜만 준 `--now` 는 자정 가격
- fixture: [price-with-time-latest](../../rust/tests/fixtures/numbers/price-with-time-latest/) — 같은 날 가장 늦은 시각 가격
- fixture: [price-with-time-list](../../rust/tests/fixtures/numbers/price-with-time-list/) — 시각 있는 `P` 의 `prices`
- fixture: [implicit-prices](../../rust/tests/fixtures/numbers/implicit-prices/) — 거래에서 나온 가격의 `pricedb`
- fixture: [register-revalued](../../rust/tests/fixtures/numbers/register-revalued/) — `reg -X` 의 Adjustment·Revalued

## 근거

- [src/report.h:851-882](../../src/report.h#L851) — -e → 평가 시점
- [src/pool.cc:516-620](../../src/pool.cc#L516) — P 파싱
- [src/iterators.cc:71-263](../../src/iterators.cc#L71) — 가격 이력 → 합성 거래
- [src/report.cc:716-790](../../src/report.cc#L716) — commodities_report 의 limit 정리
- [src/history.cc:195-245](../../src/history.cc#L195) — 시점 조회
- [src/filters.cc:1139-1255](../../src/filters.cc#L1139) — revalued
