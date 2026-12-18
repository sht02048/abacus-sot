---
type: rule
title: 질의: 나란히 쓴 term 은 OR, 인자 하나가 토큰 하나
description: 보고 질의에서 나란히 쓴 term 은 OR 다. CLI 인자 안 공백은 패턴의 일부다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports, cli]
---

최상위에서 나란히 쓴 term 은 OR 로 묶인다. AND 는 `and`/`&` 로만 쓴다. query.cc 머리말 EBNF 주석의 implicit AND 는 틀렸고 매뉴얼과 코드가 맞다. 셸 인자 하나는 공백을 포함해 패턴 하나가 된다.

## 함정

- 패턴은 대소문자를 무시하는 정규식이다. 접두어 `@`(payee) `#`(code) `%`(tag) `=`(note) `expr` 가 있다.
- 날짜 구역은 `show bold for since until` 에서만 끝나고 `only` 에서는 끝나지 않는다. 그래서 `for … only …` 는 오류다.
- print 계열은 limit 을 `any(...)` 로 감싸 거래 단위로 거른다.
- 계정 alias 는 질의 전에 펼친다.
- 날짜 구역 문자열은 period lexer 로 가는데, 이 lexer 는 peek 한 UNKNOWN 토큰을 캐시하지 못하고 버린다(빈 캐시 표시가 UNKNOWN). 그래서 `for jan only Coffee` 는 `only` 가 아니라 소문자 `'coffee'` 로 오류가 난다([query-cases-period-only](../../rust/tests/fixtures/reports/query-cases-period-only/), 근거 [src/times.cc:912-916](../../src/times.cc#L912)).

## 강제 수단

- 단위 테스트(예정): 인자 배열 → predicate 문자열(`query` 명령 출력과 비교).
- fixture: [query-cases](../../rust/tests/fixtures/reports/query-cases/) — OR/AND·인자 내 공백·접두어·구역 오류. 변형 `query-cases-*` 15개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/query.cc:30-52](../../src/query.cc#L30) — 틀린 EBNF 주석
- [src/query.cc:144-198](../../src/query.cc#L144) — scan_identifier
- [src/query.cc:595-697](../../src/query.cc#L595) — term/and/or
- [src/query.cc:807-808](../../src/query.cc#L807) — 날짜 구역 종료어
- [src/report.cc:432-531](../../src/report.cc#L432) — any() 감싸기
