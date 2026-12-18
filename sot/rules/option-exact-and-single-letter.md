---
type: rule
title: 옵션 이름은 정확히 일치, 한 글자 긴 옵션은 예외
description: 긴 옵션은 줄여 쓸 수 없지만 `--a`·`--f` 같은 한 글자 긴 옵션은 첫 글자 옵션에 연결된다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli]
---

긴 옵션 이름은 정확히 일치해야 하고 접두어로 줄여 쓸 수 없다. 그런데 옵션 조회가 첫 글자로 분기한 뒤 "이름이 한 글자면 일치" 로 처리해서, `--a`·`--f`·`--S`·`--v` 같은 한 글자 긴 옵션은 그 글자로 시작하는 특정 옵션에 연결된다. Rust 옵션 표는 "정확히 일치 + 한 글자 별칭" 두 경로로 구현한다.

## 함정

- clap 같은 접두어 자동 매칭을 켜면 틀린다.
- global scope 를 먼저 보므로 `--v` 는 version 이 아니라 verbose 다.
- 조회는 `-` 를 `_` 로 바꾸고 `name_` 부터 찾은 뒤 `name` 을 찾는다.

## 강제 수단

- fixture: [option-lookup](../../rust/tests/fixtures/cli/option-lookup/) — `--a`, `--f FILE`, `--S amount`, `--ba`(+ `--v`)

## 근거

- [src/option.h:441-448](../../src/option.h#L441) — 한 글자면 일치
- [src/option.cc:20-44](../../src/option.cc#L20) — find_option
- [src/global.cc:340](../../src/global.cc#L340) — global scope 조회
