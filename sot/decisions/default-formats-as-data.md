---
type: decision
title: 기본 format 문자열을 데이터로 옮긴다
description: 명령별 기본 format 문자열을 그대로 상수로 두고 같은 format 엔진으로 평가한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

balance·register·csv·prices·pricedb·cleared·budget·`--dc` 화면은 report.h 의 기본 format 문자열을 format 엔진으로 평가해서 나온다. Rust 도 이 문자열을 글자 그대로 상수로 두고 같은 엔진으로 평가한다. 명령마다 출력을 하드코딩하면 `-F`·`--balance-format` 으로 바꿔 넣는 경우와 기본 출력을 함께 맞출 수 없기 때문이다.

## 함정

- `bal` 은 amount_width 를 따로 주지 않으면 20 으로 강제하고 balance 형식은 max(amount_width, 20) 을 쓴다. `--amount-width` 를 작게 줘도 효과가 없다.
- register 금액 열 justify 의 두 번째 폭은 줄 시작부터 그 열 끝까지의 누적 폭이다.
- `--dc` 는 register·balance·csv 형식을 모두 바꾸고, `-j/-J` 는 plot 형식과 `--base` 를 켠다.

## 강제 수단

- 단위 테스트(예정): 기본 format 문자열이 report.h 원문과 글자 단위로 같은지.
- fixture: [default-formats](../../rust/tests/fixtures/reports/default-formats/) — 명령별 기본 출력. 변형 `default-formats-*` 11개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/report.h:572-586](../../src/report.h#L572) — balance 기본 형식
- [src/report.h:1210-1243](../../src/report.h#L1210) — register 기본 형식
- [src/report.h:700-710](../../src/report.h#L700) — csv
- [src/report.h:1172-1189](../../src/report.h#L1172) — prices/pricedb
- [src/report.h:735-817](../../src/report.h#L735) — --dc
- [src/report.cc:2217-2224](../../src/report.cc#L2217) — bal 의 amount_width 20
