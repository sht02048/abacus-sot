---
type: decision
title: xml 계정 id 는 결정적인 값으로 둔다
description: 원본의 xml 계정 id/ref 는 포인터 주소라 재현할 수 없어 계정 번호 16자리 hex 로 둔다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T00:00:00+09:00 }
tags: [reports]
---

원본 `xml` 은 `<account id=...>` 와 posting 의 `<account ref=...>` 에 계정 객체의 포인터 주소를 찍는다. 실행마다 바뀔 수 있는 값이라 Rust 는 계정 arena 번호를 같은 16자리 hex 모양으로 찍는다. id 와 ref 가 서로 맞는다는 성질만 지킨다.

## 함정

- id 를 지우고 비교하면 원본과 같아야 한다. balance 안 금액 순서(원본은 해시 순)도 지금 구현으로 원본과 같았다.
- 같은 이유로 xml 은 fixture 가 없다.

## 근거

- [src/account.cc:957-982](../../src/account.cc#L957) — put_account 의 id
- [src/post.cc:1091-1148](../../src/post.cc#L1091) — put_post 의 ref
- 티켓 [21](../../tickets/21-emacs-xml.md) 메모
