---
type: rule
title: register 열 폭 계산
description: 열 폭은 --columns > COLUMNS > stdin tty > 80 순서, 비율 상수와 축소 루프를 재현한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports, cli]
---

전체 폭은 `--columns`, 환경 변수 `COLUMNS`, stdin(stdout 아님) 의 ioctl, 80 순서로 정한다. 열마다 기본 폭을 비율 상수로 나누고, 폭 옵션을 하나도 주지 않았을 때만 account·payee 를 번갈아 줄이는 루프를 돈다. 이 순서와 상수를 그대로 옮겨야 공백 한 칸까지 맞는다.

## 함정

- date 폭은 오늘 날짜를 출력 형식으로 쓴 길이다. 기간 보고서면 payee 폭은 date+3 이다.
- 폭 옵션을 하나라도 주면 나머지는 비율값 그대로 두고 줄이지 않는다.
- `COLUMNS=0`·`COLUMNS=abc`·`--columns 0` 이면 register 는 lexical cast 오류로 exit 1, balance 는 영향 없다.
- `-w` 는 `--columns 132` 와 같다. fixture 는 COLUMNS 미설정, stdin `/dev/null` 로 기록한다.

## 강제 수단

- fixture: [register-widths](../../rust/tests/fixtures/reports/register-widths/) — columns 40/80/132, 폭 옵션 하나, `-M`. 변형 `register-widths-*` 8개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- fixture: [columns-invalid](../../rust/tests/fixtures/reports/columns-invalid/) — `COLUMNS=0` 의 stderr 와 exit 1. 변형 `columns-invalid-*` 3개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/report.cc:311-396](../../src/report.cc#L311) — 폭 결정·비율·축소 루프
- [src/report.h:1350-1353](../../src/report.h#L1350) — -w
- [src/report.cc:332-334](../../src/report.cc#L332) — date 폭
