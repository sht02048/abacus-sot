---
type: rule
title: 잔액 assertion 은 날짜 순 누계로 검사
description: `A 1 = X` 는 파일 순서가 아니라 그 posting 날짜 이하 누계로 검사한다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

잔액 assertion 과 assignment 는 그 계정 posting 가운데 날짜가 그 posting 날짜 이하인 것만 더한다. 파일 앞쪽에 있어도 더 늦은 날짜 posting 은 빠지고, 같은 거래의 앞선 posting 은 들어간다. 파일 순서 누계로 구현하면 틀린다.

## 함정

- 실제 posting 을 검사할 때 그 계정에 실제 posting 이 있으면 가상 posting 을 뺀다.
- 금액에 commodity 가 있으면 그 commodity 만 비교하고, lot 주석이 없으면 누계에서 주석을 벗긴다.
- `--permissive` 면 건너뛴다. 금액 없는 `= X` 는 차액을 채우는 assignment 이고 print 는 원문을 보여 준다.

## 강제 수단

- fixture(예정): assertion-cases — 날짜 역순·같은 거래 다중 posting·permissive·assignment print 4개. 참고 `abacus-lab/B/t10_assert.dat`, `t10b_assert_date.dat`, `t33_permissive.dat`, `t41_assign_print.dat`

## 근거

- [src/textual_xacts.cc:358-448](../../src/textual_xacts.cc#L358) — compute_balance_diff
- [src/textual_xacts.cc:711-863](../../src/textual_xacts.cc#L711) — assertion 처리
