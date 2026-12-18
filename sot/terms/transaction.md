---
type: term
title: Transaction
description: 날짜, 설명, 균형 잡힌 전기들로 이루어진 기록 단위.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal]
---

정본 이름 Transaction: 날짜와 설명, 균형 잡힌 전기들로 된 기록 단위(거래).

## 헷갈리는 점

- 원본 소스의 자료형 이름은 `xact_t` 이고, 매뉴얼 페이지도 xact 로 줄여 쓴다. Rust 에서는 줄이지 않는다.
- 매뉴얼 페이지의 `xact` 는 `entry` 명령의 동의어이기도 하다. 자료형 이름과 명령 이름을 섞지 않는다.

## 근거

- [doc/GLOSSARY.md — Transaction](../../doc/GLOSSARY.md#L53)
- [doc/abacus.1 — QUERIES](../../doc/abacus.1#L1354)
