---
type: rule
title: 원본 수정 금지
description: 원본 파일 수정과 작업 자리에 관한 조건.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: []
---

원본 파일 수정과 작업 자리에 관한 조건. 조건 문장은 아래 원문 줄이 정본이다.

## 강제 수단

- scripts/check.sh (original-unchanged) — `src lib doc cmake CMakeLists.txt` 가 HEAD 와 다르면 실패.

## 근거

- [AGENTS.md 19행](../../AGENTS.md#L19)
