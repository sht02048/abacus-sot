---
type: rule
title: xact 초안은 과거 posting 을 복사 생성자로 복사한다
description: 복사된 posting 에는 금액 식·쓴 그대로의 cost·자기 payee 가 없어서 print 가 `@ 가격` 을 찍지 않는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T00:00:00+09:00 }
tags: [reports]
---

`xact`/`entry`/`draft` 는 payee 가 가장 비슷한 과거 거래(퍼지 점수 30 이상, 정확히 같으면 바로 멈춤)를 찾아 posting 을 복사한다. 원본 복사 생성자는 `amount_expr`·`given_cost`·posting payee 를 복사하지 않는다.

## 함정

- 과거 거래가 `10 AAPL @ $150.00` 이어도 초안은 `10 AAPL` 만 찍는다(cost 는 남아 균형은 맞는다).
- 거래 상태는 늘 uncleared, 메모와 태그는 복사하되 `UUID` 는 뺀다([entry](../../rust/tests/fixtures/reports/entry/)).
- 금액 인자가 있으면 복사한 posting 의 금액을 지우고, 통화 없는 인자에는 과거 posting 의 통화를 붙여 반올림한다([xact-amount](../../rust/tests/fixtures/reports/xact-amount/)).
- 퍼지 점수는 ICU 빌드(채점 환경)에서 대소문자를 구분한다.

## 강제 수단

- fixture: [entry](../../rust/tests/fixtures/reports/entry/), [xact-amount](../../rust/tests/fixtures/reports/xact-amount/)

## 근거

- [src/post.h:116-122](../../src/post.h#L116) — post_t 복사 생성자
- [src/draft.cc:332-640](../../src/draft.cc#L332) — insert
- [src/lookup.cc:60-200](../../src/lookup.cc#L60) — 퍼지 점수
