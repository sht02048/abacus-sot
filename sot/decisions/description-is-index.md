---
type: decision
title: description 은 찾기용 요약
description: description 은 찾기 위한 한 줄 요약이고 정본이 아니다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: []
---

SoT 문서의 description 과 index 항목은 문서를 찾기 위한 한 줄 요약이다. 정본이 아니므로 요약과 본문·원문이 다르면 본문과 원문(소스, 실행 결과, 기록 파일)을 따른다. 요약은 짧게 줄이다 보니 조건이 빠질 수 있기 때문이다.

## 함정

- index 만 읽고 구현하면 조건이 빠진다. 작업에 쓰는 문서는 본문까지 읽는다.

## 강제 수단

- index.md 는 각 문서의 description 으로 다시 생성한다. 손으로 고치지 않는다.
- 검증 스크립트: description 이 80자 이하 한 줄인지 확인한다.

## 근거

- [AGENTS.md — SoT 읽는 법](../../AGENTS.md#L21)
