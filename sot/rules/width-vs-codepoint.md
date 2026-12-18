---
type: rule
title: 폭은 화면 폭, print 와 min 패딩은 코드포인트
description: justify/truncate 는 wcwidth 화면 폭, print 계정 정렬과 format min 패딩은 코드포인트 수.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

register·balance 의 justify 와 truncate 는 화면 폭(한글·CJK 2칸, ANSI escape 제외)으로 잰다. 반면 print 의 계정 이름 길이와 format 원소의 min 패딩·max 판정은 코드포인트 수로 잰다. 한 기준으로 통일하면 한글이 든 출력에서 원본과 어긋난다.

## 함정

- 넓은 문자가 자르는 경계에 걸리면 남는 칸을 `.` 로 채운다.
- print 는 한글 계정 뒤 금액이 화면에서 어긋나는 것이 원본 동작이다.

## 강제 수단

- fixture: [hangul-widths](../../rust/tests/fixtures/reports/hangul-widths/) — 한글 payee/계정 register 80·40열, 한글 계정 print. 변형 `hangul-widths-*` 4개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- 단위 테스트(예정): wcwidth 표(0폭 결합 문자, 전각 2칸).

## 근거

- [src/unistring.h:71-80](../../src/unistring.h#L71) — length 대 width
- [src/unistring.h:110-151](../../src/unistring.h#L110) — extract_by_width 의 `.` 채움
- [src/unistring.h:198-221](../../src/unistring.h#L198) — justify
- [src/format.cc:516-533](../../src/format.cc#L516) — min/max 는 length
- [src/print.cc:295-299](../../src/print.cc#L295) — print 계정 길이
