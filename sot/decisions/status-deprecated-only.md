---
type: decision
title: status 는 deprecated 만 쓴다
description: draft·stable·verified 는 적지 않고, 따르지 않을 문서에만 status: deprecated 를 단다.
generated: { by: hermes-moa/claude-opus-5-5, at: 2026-12-18T16:00:00+09:00 }
tags: []
---

문서에 draft·stable 을 적지 않는다. OKF 에서 status 가 없으면 stable 로 읽으므로 형식은 그대로 맞는다. 더 이상 따르지 않을 문서에만 `status: deprecated` 를 달고, 대체 문서가 있으면 본문에 링크한다.

## 이유

- draft 와 stable 을 가르는 기준을 재기 어렵다. 누가 언제 확인했는지를 사람이 손으로 계속 관리해야 하고, 실제로는 갱신되지 않는다(민석님 결정, 2026-12-18).
- 같은 이유로 `verified`(확인한 사람 표시)도 쓰지 않는다. 누가 썼는지는 `generated` 로만 남긴다.
- deprecated 는 "이제 따르지 말라"는 의도라서 계산할 수 없고 사람이 표시해야 한다.

## 근거

- OKF v0.2 §5.4 — status 가 없으면 stable
