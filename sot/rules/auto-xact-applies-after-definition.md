---
type: rule
title: 자동 거래는 정의 뒤 거래에만 적용
description: 자동 거래는 거래를 journal 에 넣을 때 적용되므로 정의 앞 거래에는 영향이 없다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

자동 거래는 각 거래를 journal 에 넣는 순간 그때까지 등록된 자동 거래 목록을 차례로 적용한다. 그래서 파일에서 정의보다 앞에 있는 거래는 영향을 받지 않는다. 모든 거래를 다 읽은 뒤 한꺼번에 적용하면 틀린다.

## 함정

- 적용 순서: posting 을 만드는 자동 거래 전부 → assertion 만 있는 것 → account 지시어의 check.
- 생성 posting 은 원 거래의 cleared/pending 상태를 물려받는다.
- print 는 `--generated` 가 있을 때만 생성 posting 을 보여 준다. 생성 뒤 균형을 다시 검사한다.

## 강제 수단

- fixture: [auto-xact-order](../../rust/tests/fixtures/journal/auto-xact-order/) — 정의 앞뒤 거래가 섞인 balance
- fixture: [auto-xact-order-print](../../rust/tests/fixtures/journal/auto-xact-order-print/) — 기본 print 는 생성 posting 을 숨김
- fixture: [auto-xact-order-generated](../../rust/tests/fixtures/journal/auto-xact-order-generated/) — `print --generated`
- fixture: [auto-xact-state](../../rust/tests/fixtures/journal/auto-xact-state/) — cleared 상속 `bal --cleared`
- fixture: [auto-xact-state-print](../../rust/tests/fixtures/journal/auto-xact-state-print/) — 상속된 상태의 `print --generated`

## 근거

- [src/journal.cc:541-555](../../src/journal.cc#L541) — add_xact → extend_xact
- [src/journal.cc:620-649](../../src/journal.cc#L620) — 자동 거래 적용 순서
- [src/xact.cc:1598-1606](../../src/xact.cc#L1598) — 상태 상속
- [src/xact.cc:1651](../../src/xact.cc#L1651) — verify
