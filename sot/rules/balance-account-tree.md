---
type: rule
title: balance 계정 트리 표시
description: 표시할 자식이 하나인 부모는 한 줄로 합치되, 자기 posting 이 있는 부모는 따로 찍는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

표시할 자식이 하나뿐이고 자기 posting 이 없는 부모는 자식과 합쳐 `A:B` 한 줄로 찍는다. 여기서 "자기 posting" 은 필터와 상관없이 journal 에 posting 이 있는지를 본다. 그래서 필터로 부모 posting 이 빠져도 부모가 따로 한 줄 나온다.

## 함정

- 들여쓰기는 표시된 조상 중 "표시 자식이 2개 이상이거나 자신이 표시된" 조상 수 × 2칸이다.
- 합계 0 인 계정은 `-E` 없이 숨긴다.
- 합계 줄과 구분선은 표시한 줄이 2개 이상이고 `--no-total`·`-%` 가 없을 때만 찍는다.
- `--flat` 은 자기 금액만, `--collapse-if` 는 맞는 계정의 하위를 접는다.

## 강제 수단

- fixture: [balance-tree](../../rust/tests/fixtures/reports/balance-tree/) — 합치기·필터로 빠진 부모 posting·`--flat`·`--depth`·`-n`·`--collapse-if`·`--no-total`·`-%`. 변형 `balance-tree-*` 9개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/output.cc:193-230](../../src/output.cc#L193) — post_account
- [src/output.cc:291-294](../../src/output.cc#L291) — 자기 posting 판정
- [src/output.cc:306-337](../../src/output.cc#L306) — 합계 조건
- [src/account.cc:400-422](../../src/account.cc#L400) — depth_spacer
