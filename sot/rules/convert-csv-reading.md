---
type: rule
title: convert 의 CSV 읽기는 원본 istream 동작대로
description: 머리줄 이름 → 열 종류는 첫 일치 마스크로 정하고, 필드 읽기의 따옴표 처리 버릇까지 그대로 옮긴다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T00:00:00+09:00 }
tags: [reports]
---

`convert` 는 CSV 첫 줄(주석 `#` 줄 제외)의 이름을 대소문자 무시 마스크 목록에 차례로 대어 열 종류를 정하고, 나머지 줄마다 두 posting 거래를 만든다. 필드 읽기는 원본 `istream` 의 eof/fail 플래그에 기대는 버릇이 있어 그대로 옮긴다.

## 함정

- `Posted Date`·`aux date` 는 aux 날짜, 그 밖에 `date` 를 포함하면 날짜다. `title` 도 payee 열이라 뒤쪽 `title` 열이 payee 를 덮어쓴다([convert-headers](../../rust/tests/fixtures/reports/convert-headers/), [convert-tab](../../rust/tests/fixtures/reports/convert-tab/)).
- `|…|` 필드는 닫는 `|` 를 되돌려 놓아 다음 필드가 다시 `|` 로 시작한다. 닫는 따옴표가 없으면 마지막 글자가 한 번 더 붙는다.
- 줄 번호는 머리줄과 주석을 빼고 센 데이터 행 번호다. 출력은 끝에 한꺼번에 하므로 중간 행 오류면 앞 행도 찍히지 않는다([convert-bad-date](../../rust/tests/fixtures/reports/convert-bad-date/)).
- 중복 판정 키는 `UUID` 열 값, 없으면 CSV 줄 그대로의 SHA-1 이다([convert-duplicate](../../rust/tests/fixtures/reports/convert-duplicate/)). cost 열을 읽으면 균형 posting 금액은 cost 의 반대가 된다([convert-auto-match](../../rust/tests/fixtures/reports/convert-auto-match/)).

## 강제 수단

- fixture: `convert-*` 10개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/csv.cc:41-120](../../src/csv.cc#L41) — read_field·next_line·read_index
- [src/csv.cc:124-300](../../src/csv.cc#L124) — read_xact
- [src/csv.h:115-130](../../src/csv.h#L115) — 머리줄 마스크 순서
- [src/convert.cc:23-160](../../src/convert.cc#L23) — 중복·계정·출력
