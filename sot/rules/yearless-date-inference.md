---
type: rule
title: 연도 없는 날짜의 연도 추론
description: 연도 없는 날짜는 year 지시어 > --now > 오늘 순으로 연도를 정하고 뒤 둘만 월을 되감는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal, cli]
---

`year` 지시어가 있으면 그 해를 쓰고 월 되감기를 하지 않는다. 없으면 `--now` 또는 실제 오늘의 연도를 쓰는데, 파싱한 월이 기준 월보다 뒤면 1년을 뺀다. 오늘에 의존하므로 fixture 는 늘 `--now` 나 `year` 로 고정한다.

## 함정

- include 한 파일 안의 `year` 는 부모 파일로 새지 않는다.
- `apply year … end apply year` 가 끝나면 연도 미지정 상태로 돌아간다.

## 강제 수단

- fixture: [year-inference](../../rust/tests/fixtures/journal/year-inference/) — `year` 지시어, 되감기 없음
- fixture: [year-inference-now](../../rust/tests/fixtures/journal/year-inference-now/) — `--now` 기준 월 되감기
- fixture: [year-inference-include](../../rust/tests/fixtures/journal/year-inference-include/) — include 안 `year` 격리
- fixture: [year-inference-apply](../../rust/tests/fixtures/journal/year-inference-apply/) — `apply year` 범위
- fixture: [year-inference-legacy](../../rust/tests/fixtures/journal/year-inference-legacy/) — `Y` 지시어

## 근거

- [src/times.cc:241-270](../../src/times.cc#L241) — 연도 추론과 되감기
- [src/textual_directives.cc:511-566](../../src/textual_directives.cc#L511) — year/apply year
- [src/textual_directives.cc:388-414](../../src/textual_directives.cc#L388) — include 전후 저장·복원
