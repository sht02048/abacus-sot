---
type: decision
title: 원본 출력의 정본은 기록 파일
description: 원본 출력의 정본은 rust/tests/fixtures/ 의 기록 파일이다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: []
---

원본의 출력(표준 출력, 표준 오류, 종료 코드)은 `rust/tests/fixtures/` 의 기록 파일이 정본이다. 티켓과 SoT 에는 경로만 적는다.

## 이유와 제약

- 티켓과 SoT 에 출력 내용을 옮겨 적지 않는다. 사본이 생기면 어느 쪽이 맞는지 가릴 수 없게 된다.
- 기록 파일은 이 폴더의 원본을 빌드해 돌린 결과여야 한다. [쓸 수 있는 근거](../rules/allowed-evidence.md) 참조.
