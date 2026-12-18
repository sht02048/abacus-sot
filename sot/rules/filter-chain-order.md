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

## 강제 수단

- fixture: [limit-show-only](../../rust/tests/fixtures/reports/limit-show-only/) — 같은 질의를 limit·show·only 로 비교 3개. 변형 `limit-show-only-*` 8개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- fixture: [quick-reports](../../rust/tests/fixtures/reports/quick-reports/) — 목록형 명령에 `--depth`/`-S` 를 줘 무시되는지. 변형 `quick-reports-*` 2개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/chain.cc:54-151](../../src/chain.cc#L54) — 바깥 체인
- [src/chain.cc:172-448](../../src/chain.cc#L172) — 안쪽 체인
- [src/report.cc:553-600](../../src/report.cc#L553) — posts_report 대 quick
- [src/report.cc:2211-2303](../../src/report.cc#L2211) — 명령 → reporter
