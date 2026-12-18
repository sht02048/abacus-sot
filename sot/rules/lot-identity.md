---
type: rule
title: lot 정체성은 annotation 전체로 정한다
description: annotation 이 하나라도 다르면 다른 lot 이다. 사용자 값과 계산값만 근사로 맞춘다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers, journal]
---

lot 은 (가격, 날짜, 태그, fixated) 가 모두 같아야 같은 lot 이고, 하나라도 다르면 따로 쌓인다. `@` 매입은 가격과 거래일이 든 계산 lot 을 만들기 때문에, 날짜 없이 같은 가격으로 팔면 상쇄되지 않는다. 계산 lot 과 사용자가 쓴 lot 만 작은 자릿수에서 roundto 로 같고 후보가 하나일 때 붙는다.

## 함정

- `@@` 의 per-unit 은 qty 자릿수 + 가격 commodity 자릿수 + 6 자리에서 half-away 로 정규화한다.
- 사용자 lot 끼리는 근사로 붙지 않는다.
- 기본 bal 은 annotation 을 지우고 합친다. `--lots`·`--lot-prices`·`--lot-dates`·`--lots-actual` 이 무엇을 남길지 정한다.
- 출력 순서는 annotation 비교 순서(없는 쪽 먼저, 가격 commodity → 가격 → 날짜 → 태그)다.

## 강제 수단

- fixture: [lot-options](../../rust/tests/fixtures/numbers/lot-options/) — `--lots`
- fixture: [lot-options-prices](../../rust/tests/fixtures/numbers/lot-options-prices/) — `--lot-prices`
- fixture: [lot-options-dates](../../rust/tests/fixtures/numbers/lot-options-dates/) — `--lot-dates`
- fixture: [lot-options-actual](../../rust/tests/fixtures/numbers/lot-options-actual/) — `--lots-actual`
- fixture: [lot-per-unit-digits](../../rust/tests/fixtures/numbers/lot-per-unit-digits/) — `@@` 나눗셈 자릿수(가격 commodity 자릿수 0)
- fixture: [lot-fuzzy-match](../../rust/tests/fixtures/numbers/lot-fuzzy-match/) — 계산 lot 과 사용자 lot 매칭

## 근거

- [src/pool.cc:242-300](../../src/pool.cc#L242) — fuzzy 비교
- [src/pool.cc:385-495](../../src/pool.cc#L385) — exchange 와 정규화
- [src/annotate.cc:34-97](../../src/annotate.cc#L34) — annotation 순서
- [src/annotate.cc:408-451](../../src/annotate.cc#L408) — strip
