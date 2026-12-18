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
- `--v` 는 version 이 아니라 verbose 다(global 표에서 `OPT_(verbose)` 가 `version` 보다 앞서 한 글자를 잡는다).
- 명령줄 조회 순서는 session → report → global 이다(bind scope 가 report 를 먼저 보고 report 는 session 을 먼저 본다). 장부·init 의 `--opt` 줄과 REPL 줄은 report 만 봐서 global 옵션(`--init-file`·`--script` 등)이 `Illegal option` 이다.
- `on(whence)` 로 값 있는 옵션을 켜거나 `on(whence, str)` 로 플래그를 켜면 핸들러 본문이 돌지 않는다(빈 기반 핸들러). `?normalize` 의 `sort-xacts` 가 `sort-all` 을 끄지 않는 이유다.
- 조회는 `-` 를 `_` 로 바꾸고 `name_` 부터 찾은 뒤 `name` 을 찾는다.

## 강제 수단

- fixture: [option-lookup](../../rust/tests/fixtures/cli/option-lookup/) — `--a`, `--f FILE`, `--S amount`, `--ba`(+ `--v`)

## 근거

- [src/option.h:441-448](../../src/option.h#L441) — 한 글자면 일치
- [src/option.cc:20-44](../../src/option.cc#L20) — find_option
- [src/global.cc:340](../../src/global.cc#L340) — global scope 조회
- [src/scope.h:225](../../src/scope.h#L225) — bind scope 는 report 를 먼저 조회
- [src/report.cc:1882](../../src/report.cc#L1882) — report 는 session 을 먼저 조회
- [src/option.h:303](../../src/option.h#L303) — `on()` 두 형태와 handler_thunk
