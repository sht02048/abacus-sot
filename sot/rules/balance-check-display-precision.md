---
type: rule
title: 균형 0 판정은 표시 자릿수 기준
description: 거래 균형의 0 판정은 commodity 표시 자릿수로 반올림한 값으로 한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal, numbers]
---

최종 균형 검사는 남은 금액을 commodity 의 현재 표시 자릿수로 반올림해 0 인지 본다. 보통은 파싱하면서 자릿수가 늘어 사실상 정확한 비교가 되지만, `commodity … format` 으로 자릿수를 고정하면 그보다 작은 차이는 균형으로 통과한다. 정확한 유리수를 0 과 엄밀히 비교하는 구현은 여기서 틀린다.

## 함정

- 반대로 2-commodity 가격 추정에서는 정확한 값(is_realzero)으로 0 을 본다.
- 표시 자릿수 상태는 [commodity 표시 자릿수](commodity-precision-learned.md) 규칙을 따른다.

## 강제 수단

- fixture: [balance-precision](../../rust/tests/fixtures/journal/balance-precision/) — format 선언 2자리에서 셋째 자리 차이 통과
- fixture: [balance-precision-undeclared](../../rust/tests/fixtures/journal/balance-precision-undeclared/) — 선언 없으면 셋째 자리 차이 불균형
- fixture: [balance-precision-visible-diff](../../rust/tests/fixtures/journal/balance-precision-visible-diff/) — 선언 자릿수 안의 차이는 불균형

## 근거

- [src/xact.cc:847-866](../../src/xact.cc#L847) — cost 자릿수 임시 확장
- [src/xact.cc:925-939](../../src/xact.cc#L925) — is_zero 균형 판정
- [src/xact.cc:381-389](../../src/xact.cc#L381) — 가격 추정의 is_realzero
- [src/textual_directives.cc:824-845](../../src/textual_directives.cc#L824) — format 고정
