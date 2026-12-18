---
type: rule
title: 날짜 파싱: 형식 순서·구분자·오류 문구
description: 날짜는 정해진 형식 순서로 시도하고 `-`/`.` 을 `/` 로 바꿔 파싱하며 왕복 검증한다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

기본 날짜 형식 목록을 정해진 순서로 시도하고, 그 전에 입력의 `.` 과 `-` 를 `/` 로 바꾼다. 파싱한 날짜를 다시 문자열로 만들어 입력과 맞는지 확인하고, 형식이 일부만 맞았는데 왕복 결과가 다르면 다음 형식으로 넘어가지 않고 바로 Invalid date 오류를 낸다. 날짜 라이브러리의 예외 문구도 그대로 stderr 에 나온다.

## 함정

- Rust 날짜 라이브러리의 오류 문구를 쓰면 틀린다. 원본 문구를 재현한다.
- `--input-date-format` 을 주면 구분자 변환을 끄고 그 형식을 맨 앞에 넣는다.

## 강제 수단

- fixture(예정): date-formats — 정상 3·오류 문구 3·input-date-format 2. 참고 `abacus-lab/B/t05_dates.dat`, `t05b_2digit.dat`, `t05c_bad.dat`, `t37_input_fmt.dat`

## 근거

- [src/times.cc:2507-2512](../../src/times.cc#L2507) — reader 목록 순서
- [src/times.cc:197-296](../../src/times.cc#L197) — 정규화·왕복 검증
- [src/times.cc:136-153](../../src/times.cc#L136) — tm_year 사전 채움
