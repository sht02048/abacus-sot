---
type: rule
title: 숫자 구두점 해석은 commodity 상태에 달려 있다
description: `1,000` 의 뜻은 그 commodity 가 이미 소수점 쉼표 스타일인지에 따라 달라진다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers, journal]
---

수량의 `,` 와 `.` 역할은 오른쪽부터 훑으며 정하고, 그 commodity 가 이미 소수점 쉼표 스타일인지에 따라 해석이 바뀐다. 문자열만 보고 고정 규칙으로 파싱하면 같은 글자가 다른 값이 되는 경우를 놓친다. 판정 실패 때 나오는 오류 문구 5종도 출력 비교 대상이다.

## 함정

- 쉼표 뒤 숫자가 3자리가 아니거나, 쉼표 하나 뒤가 4자리 이상이거나, 정수부가 0이면 소수점 쉼표로 본다.
- 쉼표 다음에 마침표가 오면 유럽식으로 다시 해석한다. `'` 는 늘 천단위다.
- 끝에 붙은 `.` 은 소수 0자리 표시다.
- commodity 에 이미 소수점 쉼표 스타일이 있으면 `.` 은 천단위로만 받고, 아니면 오류다.

## 강제 수단

- fixture: [punctuation-ambiguity](../../rust/tests/fixtures/numbers/punctuation-ambiguity/) — 판정 경우들의 bal
- fixture: [punctuation-errors](../../rust/tests/fixtures/numbers/punctuation-errors/) — thousand-mark period 오류
- fixture: [punctuation-errors-periods](../../rust/tests/fixtures/numbers/punctuation-errors-periods/) — Too many periods 오류

## 근거

- [src/amount.cc:1518-1548](../../src/amount.cc#L1518) — parse_quantity, 끝 `.` 처리
- [src/amount.cc:1692-1798](../../src/amount.cc#L1692) — 판정 루프와 오류 문구
