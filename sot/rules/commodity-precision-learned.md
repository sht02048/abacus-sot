---
type: rule
title: commodity 표시 자릿수는 파일 전체에서 배운다
description: posting 금액이 자릿수를 올리고 가격·cost·lot 가격은 올리지 않으며 format 은 고정한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers, journal]
---

commodity 의 표시 자릿수는 posting 금액을 파싱할 때마다 최댓값으로 올라간다. 출력은 파싱이 끝난 뒤라서 뒤쪽 거래 하나가 앞쪽 거래의 출력 자릿수까지 바꾼다. 이 상태를 commodity 에 두고 전체 파싱 뒤에 출력해야 원본과 맞는다.

## 함정

- `@` cost, `{}` lot 가격, `P` 가격은 자릿수를 배우지 않는다. 대신 그 금액은 자기 자릿수를 유지한다.
- `P` 가격은 대상 commodity 가 자릿수 0 이고 아직 알려지지 않았을 때만 임시로 자릿수를 정한다. 이후 소수 posting 은 덮어쓰지만 정수 posting 은 못 덮는다.
- `commodity … format` 과 `D` 지시어는 자릿수를 정하고 고정한다. `--decimal-places N` 은 큰 자릿수만 N 으로 낮춘다.

## 강제 수단

- fixture: [precision-backpropagation](../../rust/tests/fixtures/numbers/precision-backpropagation/) — 뒤 거래가 앞 register 자릿수를 바꿈
- fixture: [precision-from-price](../../rust/tests/fixtures/numbers/precision-from-price/) — `P` 만으로 정해지는 자릿수
- fixture: [precision-format-fixed](../../rust/tests/fixtures/numbers/precision-format-fixed/) — format 고정과 `--decimal-places`
- fixture: [precision-default-directive](../../rust/tests/fixtures/numbers/precision-default-directive/) — `D` 지시어

## 근거

- [src/amount.cc:1800-1833](../../src/amount.cc#L1800) — 파싱 때 자릿수 갱신
- [src/pool.cc:589-602](../../src/pool.cc#L589) — P 가격의 임시 자릿수
- [src/textual_xacts.cc:659](../../src/textual_xacts.cc#L659) — cost 는 NO_MIGRATE
- [src/textual_directives.cc:830-843](../../src/textual_directives.cc#L830) — format 고정
- [src/textual_directives.cc:117-134](../../src/textual_directives.cc#L117) — D 지시어
- [src/report.cc:176-184](../../src/report.cc#L176) — --decimal-places
