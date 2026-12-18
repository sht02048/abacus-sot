---
type: rule
title: 자동 거래 금액: 무기호는 배수, 기호는 고정
description: 자동 거래 템플릿 금액은 commodity 가 없으면 일치 금액의 배수, 있으면 고정 금액이다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

자동 거래 조건은 거래가 아니라 posting 마다 평가하고, 일치한 posting 마다 템플릿 posting 을 만든다. 템플릿 금액에 commodity 가 없으면 일치한 posting 금액에 곱하고(commodity 도 그쪽을 따름), 있으면 그 금액을 그대로 쓴다.

## 함정

- 계정 이름의 `$account` 같은 `$name` 은 일치한 posting 기준으로 치환한다.
- 다른 자동 거래가 만든 posting 에는 다시 일치시키지 않지만, 균형용으로 생성된 posting 에는 일치시킨다.
- 자동 거래 assertion 실패 메시지는 정규화한 식으로, 거래 안 `assert` 는 원문으로 찍혀 서로 다르다.
- 조건 결과를 계정 이름별로 기억하는 건 조건이 계정 일치(`account =~`, `==`, `!`, `and`, `or`, `?:`)로만 되어 있을 때뿐이다. `expr amount > 5` 같은 조건까지 기억하면 같은 계정의 두 번째 posting 이 첫 결과를 따라가서 틀린다([auto-xact-amounts](../../rust/tests/fixtures/journal/auto-xact-amounts/)).

## 강제 수단

- fixture: [auto-xact-amounts](../../rust/tests/fixtures/journal/auto-xact-amounts/) — 배수 금액과 고정 금액
- fixture: [auto-xact-amounts-account](../../rust/tests/fixtures/journal/auto-xact-amounts-account/) — `$account` 치환
- fixture: [auto-xact-amounts-assert](../../rust/tests/fixtures/journal/auto-xact-amounts-assert/) — 자동 거래 assert 메시지(정규화한 식)
- fixture: [auto-xact-amounts-assert-directive](../../rust/tests/fixtures/journal/auto-xact-amounts-assert-directive/) — 거래 안 assert·assert/check 지시어 메시지(원문 식)

## 근거

- [src/xact.cc:1406-1415](../../src/xact.cc#L1406) — 생성 posting 제외 규칙
- [src/xact.cc:1494-1517](../../src/xact.cc#L1494) — 배수/고정
- [src/xact.cc:1545-1564](../../src/xact.cc#L1545) — $ 치환
- [src/xact.cc:1477-1479](../../src/xact.cc#L1477) — 정규화된 식 출력
- [src/xact.cc:1303-1342](../../src/xact.cc#L1303) — post_pred 가 못 다루는 연산자면 빠른 경로와 기억을 끈다
