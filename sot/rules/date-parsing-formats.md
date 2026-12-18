---
type: rule
title: 날짜 파싱: 형식 순서·구분자·오류 문구
description: 날짜는 정해진 형식 순서로 시도하고 `-`/`.` 을 `/` 로 바꿔 파싱하며 왕복 검증한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

기본 날짜 형식 목록을 정해진 순서로 시도하고, 그 전에 입력의 `.` 과 `-` 를 `/` 로 바꾼다. 파싱한 날짜를 다시 문자열로 만들어 입력과 맞는지 확인하고, 형식이 일부만 맞았는데 왕복 결과가 다르면 다음 형식으로 넘어가지 않고 바로 Invalid date 오류를 낸다. 날짜 라이브러리의 예외 문구도 그대로 stderr 에 나온다.

## 함정

- Rust 날짜 라이브러리의 오류 문구를 쓰면 틀린다. 원본 문구를 재현한다.
- `--input-date-format` 을 주면 구분자 변환을 끄고 그 형식을 맨 앞에 넣는다.
- 숫자는 glibc strptime 식으로 읽는다: 한 자리 읽은 뒤 다음 자리를 붙이면 상한(`%m` 12, `%d` 31)을 넘을 때 멈춘다. 그래서 `%m/%d` 는 `2024/...` 를 `2` 로 읽고 `/` 에서 실패해 다음 형식으로 넘어가고, `24/01/15` 는 `%Y/%m/%d` 에서 24년이 되어 연도 범위 오류가 난다([date-formats-two-digit-year](../../rust/tests/fixtures/journal/date-formats-two-digit-year/)).

## 강제 수단

- fixture: [date-formats](../../rust/tests/fixtures/journal/date-formats/) — `-`·`.`·한 자리 월일 정상
- fixture: [date-formats-invalid](../../rust/tests/fixtures/journal/date-formats-invalid/) — 없는 날짜·잘못된 월 오류 3개
- fixture: [date-formats-two-digit-year](../../rust/tests/fixtures/journal/date-formats-two-digit-year/) — 두 자리 연도 오류
- fixture: [date-formats-bare-year](../../rust/tests/fixtures/journal/date-formats-bare-year/) — 숫자만 있는 줄의 Invalid date
- fixture: [date-formats-input-default](../../rust/tests/fixtures/journal/date-formats-input-default/) — 기본 형식으로 `15.01.2024` 실패
- fixture: [date-formats-input-option](../../rust/tests/fixtures/journal/date-formats-input-option/) — `--input-date-format` 으로 성공

## 근거

- [src/times.cc:2507-2512](../../src/times.cc#L2507) — reader 목록 순서
- [src/times.cc:197-296](../../src/times.cc#L197) — 정규화·왕복 검증
- [src/times.cc:136-153](../../src/times.cc#L136) — tm_year 사전 채움
