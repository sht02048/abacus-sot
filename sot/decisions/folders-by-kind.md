---
type: decision
title: SoT 폴더는 종류로만 나눈다
description: SoT 폴더는 종류(decision·term·rule)로만 나누고 영역은 tags 로 표시한다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: []
---

SoT 폴더는 종류(decisions, terms, rules)로만 나누고, 영역(numbers, journal, reports, cli)은 frontmatter `tags` 로 표시한다. 한 문서가 여러 영역에 걸치는 일이 잦아서(예: 종료 코드는 장부와 명령줄 모두) 영역 폴더로 나누면 문서가 겹치거나 한쪽에서 안 보이기 때문이다.

## 함정

- 영역이 겹치는 내용은 문서 하나로 합치고 tags 를 여러 개 단다. 영역마다 사본을 두지 않는다.
- 영역이 없는 과정·해커톤 조건 문서는 `tags: []` 로 둔다.

## 강제 수단

- 검증 스크립트: sot/ 아래 폴더가 decisions, terms, rules 셋뿐이고 모든 개념 문서에 tags 가 있는지 확인한다.

## 근거

- [sot/index.md](../index.md)
