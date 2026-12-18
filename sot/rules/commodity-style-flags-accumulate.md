---
type: rule
title: commodity 스타일 플래그는 OR 로만 쌓인다
description: 접미·띄어쓰기·천단위·소수점 쉼표 플래그는 한 번 켜지면 꺼지지 않는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [numbers]
---

금액을 파싱할 때마다 commodity 에 스타일 플래그를 더하기(OR)만 한다. 그래서 같은 commodity 를 접두와 접미로 섞어 쓰면 한 번이라도 켜진 플래그(접미, 띄어쓰기, 천단위 구분)가 전체 출력에 적용된다. "처음 본 스타일" 이나 "마지막 스타일" 로 구현하면 틀린다.

## 함정

- posting 에 한 번도 나오지 않고 가격이나 `-X` 대상으로만 나온 commodity 는 플래그가 없어 접두·붙여쓰기로 찍힌다.

## 강제 수단

- fixture: [style-mixed-prefix-suffix](../../rust/tests/fixtures/numbers/style-mixed-prefix-suffix/) — 접두·접미 혼용 commodity 의 bal
- fixture: [style-price-only-commodity](../../rust/tests/fixtures/numbers/style-price-only-commodity/) — 가격 전용 commodity 의 `-X`

## 근거

- [src/amount.cc:1583-1626](../../src/amount.cc#L1583) — 접미·띄어쓰기 판정
- [src/amount.cc:1805](../../src/amount.cc#L1805) — add_flags 로 누적
- [src/amount.cc:1991-2029](../../src/amount.cc#L1991) — 출력 때 접두·접미·공백
