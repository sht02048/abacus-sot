---
type: rule
title: merged 옵션 식의 오류에는 식 맥락 줄이 없다
description: --amount·--total·--display-* 처럼 합쳐진 옵션 식이 실패하면 "While evaluating value expression" 줄 없이 함수·변환 맥락만 찍힌다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T03:00:00+09:00 }
tags: [reports]
---

`merged_expr_t::real_calc` 는 일부러 식 맥락을 붙이지 않는다(부분 최적화된 트리가 엉뚱한 식을 보여 주기 때문). 그래서 `bal --percent` 가 여러 통화 합계에서 실패하면 stderr 는 `While converting … to an amount:` → `While calling function 'percent (…)':` → `Error:` 만 있다. 일반 식(`--limit`, format 의 `%(…)` 등)은 그대로 맥락이 붙는다.

## 함정

- `percent(a, b)` 는 GCC 가 오른쪽 피연산자를 먼저 평가해서 둘째 인자가 먼저 풀린다. 오류 줄의 인자 표시가 `(<#EXPR scrub(total)>, $1,950.00 …)` 꼴이다.
- balance → amount 변환 실패에는 `While converting <balance 출력> to an amount:` 맥락이 붙는다.

## 강제 수단

- `rust/src/expr/mod.rs` 의 `Expr::merged`(`Report::option_expr` 가 켬)

## 근거

- [src/expr.cc:333-353](../../src/expr.cc#L333) — merged 식은 맥락 없이 계산
- [src/report.cc:1344-1347](../../src/report.cc#L1344) — fn_percent
- [src/value.cc:1530-1547](../../src/value.cc#L1530) — balance → amount 변환 맥락
