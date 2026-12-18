---
type: decision
title: 섞인 통화 정렬은 libstdc++ stable_sort 를 따른다
description: balance 정렬 키가 섞인 --sort 는 libstdc++ stable_sort 순서를 재현한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

`--sort` 비교에서 여러 통화가 섞인 balance 값은 어떤 값과도 같음으로 처리돼 비교가 strict weak ordering 이 아니다. 그래서 결과 순서는 stable_sort 알고리즘 내부에 달려 있다. 채점 기대값은 Debian(libstdc++)에서 나오므로 Rust 는 libstdc++ stable_sort(버퍼 merge sort, 짧은 구간 insertion sort)와 같은 순서를 내게 구현한다.

## 함정

- Rust `sort_by` 는 안정 정렬이지만 비추이적 비교에서는 libstdc++ 와 순서가 다를 수 있다.
- 계정 정렬에서 자기 posting 이 없는 부모는 `amount` 를 `total` 로 바꿔 평가한다.
- register `-S` 는 정렬한 순서로 running total 을 다시 쌓는다.

## 강제 수단

- fixture: [sort-single-commodity](../../rust/tests/fixtures/reports/sort-single-commodity/) — 단일 통화 정렬(필수). 변형 `sort-single-commodity-*` 4개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- fixture: [sort-mixed-commodity](../../rust/tests/fixtures/reports/sort-mixed-commodity/) — Debian 에서 기록한 혼합 통화 `bal -S -total`. 변형 `sort-mixed-commodity-*` 4개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/value.cc:2713-2738](../../src/value.cc#L2713) — balance 비교 건너뛰기
- [src/value.cc:1139-1150](../../src/value.cc#L1139) — 다른 통화 비교
- [src/compare.cc:20-51](../../src/compare.cc#L20) — amount→total 치환
- [src/iterators.cc:300-340](../../src/iterators.cc#L300) — stable_sort 호출
- [fixture 는 Debian 12 에서 기록](fixtures-recorded-on-linux.md)
