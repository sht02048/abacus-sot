---
type: decision
title: spec 은 티켓에 둔다
description: spec 의 자리는 SoT 가 아니라 tickets/ 의 티켓이다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: []
---

spec 은 SoT 가 아니라 `tickets/` 의 티켓에 둔다. 구현이 끝나면 코드와 테스트가 정본이다.

## 이유와 제약

- SoT 에는 결정, 용어, 규칙만 둔다. 동작 명세를 SoT 문서로 만들지 않는다.
- 티켓은 구현이 끝날 때까지만 spec 의 자리다. 끝난 뒤 티켓과 코드가 다르면 코드와 테스트를 따른다.
