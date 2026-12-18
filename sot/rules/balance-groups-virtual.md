---
type: rule
title: real 과 가상 posting 은 따로 균형
description: real 과 [balanced virtual] posting 은 각각 0 이어야 하고, (virtual) 은 균형에서 빠진다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

거래 균형은 실제 posting 합계와 `[Acct]` posting 합계를 따로 모아 각각 0 인지 본다. `(Acct)` 는 합계에서 빠진다. 한 합계로 모으면 `[ ]` 단독 불균형을 놓친다.

## 함정

- 금액이 빈 posting 은 그룹마다 하나만 허용한다. 두 번째면 오류다.
- 둘 중 하나의 계정 이름이 숫자나 `)`·`}`·`]` 로 끝나면 오류 메시지가 misspelled 쪽으로 바뀐다. 금액 앞 공백이 한 칸뿐인 실수를 알려 주려는 의도다.

## 강제 수단

- fixture: [virtual-balance](../../rust/tests/fixtures/journal/virtual-balance/) — 실제·`[ ]`·`( )` 가 섞인 정상 거래
- fixture: [virtual-balance-unbalanced](../../rust/tests/fixtures/journal/virtual-balance-unbalanced/) — `[ ]` 단독 불균형
- fixture: [virtual-balance-two-null](../../rust/tests/fixtures/journal/virtual-balance-two-null/) — 빈 금액 2개
- fixture: [virtual-balance-misspelled](../../rust/tests/fixtures/journal/virtual-balance-misspelled/) — misspelled 메시지

## 근거

- [src/xact.cc:281-317](../../src/xact.cc#L281) — 그룹 분리와 null 규칙
- [src/xact.cc:129-135](../../src/xact.cc#L129) — special char
- [src/xact.cc:941-948](../../src/xact.cc#L941) — 가상 잔액 검사
- [src/textual_xacts.cc:515-533](../../src/textual_xacts.cc#L515) — `[ ]`/`( )` 판정
