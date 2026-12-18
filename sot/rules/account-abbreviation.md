---
type: rule
title: 계정 축약 알고리즘은 코드 산식대로
description: 계정 축약은 코드의 세그먼트별 가중 감소 산식을 그대로 옮긴다. 주석 산식은 틀렸다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

`--truncate` 를 주지 않고 abbrev_len 이 0 보다 크면(기본 2) account 열은 ABBREVIATE 로 줄인다. 마지막 세그먼트는 두고 앞 세그먼트를 코드의 산식(counter*3 가중)으로 반복해 줄이며, 그래도 넘치면 앞쪽을 `..` 로 자른다. 코드 주석의 산식과 예시는 실제 코드와 다르므로 코드를 따른다.

## 함정

- 세그먼트는 abbrev_len 아래로 줄이지 않고, 자른 끝이 공백이면 한 칸 더 자른다. 폭이 3 미만이면 `..` 없이 앞에서 자른다.
- `--truncate abbreviate` 는 오류다. `--abbrev-len 0` 과 큰 abbrev_len 의 동작은 매뉴얼과 다르다.
- `--truncate` 값은 전역이라 payee 등 다른 열에도 적용된다.

## 강제 수단

- 단위 테스트(예정): 원본 출력 20개 이상을 기준으로 한 축약 산식 테스트.
- fixture: [abbreviation](../../rust/tests/fixtures/reports/abbreviation/) — 기본·`--account-width`·`--abbrev-len`·`--truncate` 변형. 변형 `abbreviation-*` 10개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/format.cc:541-748](../../src/format.cc#L541) — 축약 구현
- [src/format.cc:673](../../src/format.cc#L673) — 감소 산식
- [src/format.cc:728-733](../../src/format.cc#L728) — 앞쪽 `..`
- [src/report.h:1305-1316](../../src/report.h#L1305) — --truncate
