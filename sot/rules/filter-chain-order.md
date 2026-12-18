---
type: rule
title: 필터 체인 순서
description: limit 은 계산 전에 빼고 show/only 는 계산 뒤 표시만 거른다. 목록형 명령은 바깥 체인만 탄다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

`--limit`(질의 본문)은 계산 전에 posting 을 빼고, `show`(`--display`)와 `only` 는 running total 을 모두 계산한 뒤 표시만 거른다. 체인 순서(바깥: anon → pivot-only → limit → budget/forecast, 안쪽: related … show → head/tail)가 결과를 정하므로 순서를 그대로 옮긴다.

## 함정

- `accounts`·`payees`·`commodities`·`tags`·`stats` 는 바깥 체인만 타고 depth·sort·head 같은 안쪽 체인은 타지 않는다.
- register 의 `-n`/`--depth` 는 거래 안 posting 을 합친다.
- `--depth N` 의 합친 posting 은 계정 포인터 순(= 계정이 처음 생긴 순서)으로 나온다. `-n` 은 표시될 posting 이 하나뿐이면 합치지 않고 거래의 마지막 posting 을 그대로 넘긴다([limit-show-only-depth](../../rust/tests/fixtures/reports/limit-show-only-depth/), [limit-show-only-collapse](../../rust/tests/fixtures/reports/limit-show-only-collapse/)).
- 필터가 만든 posting(subtotal·interval·`<Adjustment>`·`<Revalued>`)은 늘 그 계정의 posting 목록에 붙는다. 그래서 `bal -M` 은 원래 posting 대신 기간별 생성 posting 으로 합계를 낸다. `--date`·`--account`·`--payee`·`--pivot` 이 만드는 거래 복사본은 posting 목록이 빈 채 시작하므로 `print --payee …` 는 머리줄만 찍는다.
- budget 은 바깥 사슬에서 limit → date 정렬 → budget → limit 순이다. 예산 계정의 하위 계정 posting 은 예산 계정으로 "보고 계정"이 바뀌어 register 의 계정 이름·balance 합계·`-M` subtotal 이 모두 부모 계정으로 나온다(하위 계정 줄은 사라진다). forecast 는 마지막 거래 뒤가 아니라 `--now` 가 든 기간부터 만든다([forecast-register](../../rust/tests/fixtures/reports/forecast-register/)).
- `--sort` 식은 사슬을 만들 때 파싱하므로 식 오류는 출력 한 줄 없이 난다([sort-single-commodity-error](../../rust/tests/fixtures/reports/sort-single-commodity-error/)).

## 강제 수단

- fixture: [limit-show-only](../../rust/tests/fixtures/reports/limit-show-only/) — 같은 질의를 limit·show·only 로 비교 3개. 변형 `limit-show-only-*` 8개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- fixture: [quick-reports](../../rust/tests/fixtures/reports/quick-reports/) — 목록형 명령에 `--depth`/`-S` 를 줘 무시되는지. 변형 `quick-reports-*` 2개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/chain.cc:54-151](../../src/chain.cc#L54) — 바깥 체인
- [src/chain.cc:172-448](../../src/chain.cc#L172) — 안쪽 체인
- [src/temps.cc:10-66](../../src/temps.cc#L10) — copy_xact(posting 없이 복사)·create_post(계정에 늘 연결)
- [src/report.cc:553-600](../../src/report.cc#L553) — posts_report 대 quick
- [src/report.cc:2211-2303](../../src/report.cc#L2211) — 명령 → reporter
