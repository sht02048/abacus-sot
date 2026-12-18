---
type: rule
title: 명령줄 토큰 규칙
description: `--opt=v` 는 불린이면 값을 무시하고, 짧은 옵션 묶음은 값을 다음 argv 에서 가져온다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli]
---

`--name=value` 는 값을 바로 붙이지만 불린 옵션은 값을 무시하고 켜기만 한다. 짧은 옵션은 글자마다 하나씩이고 값은 다음 argv 에서 가져온다. `--` 는 옵션 해석을 끝낸다. 옵션은 명령 앞뒤 어디에 와도 되고 같은 옵션이 여러 번이면 마지막 값이 이긴다. 일반 getopt 동작과 다른 곳이 많아 직접 구현한다.

## 함정

- 오류 문구에는 `=value` 까지 포함한 토큰 전체가 들어간다.
- `-` 하나만 쓴 경우의 오류 문구는 소문자·대시 두 개로 다른 경우와 모양이 다르다.
- `-1` 같은 음수 인자는 옵션으로 해석돼 오류다.
- 짧은 옵션의 값 누락 오류도 긴 이름으로 찍는다.

## 강제 수단

- fixture: [argv-tokens](../../rust/tests/fixtures/cli/argv-tokens/) — `-ft.dat`, `-fE`, `-`, `--`, `bal -1`, `--frob=1`, `--empty=no`, 같은 옵션 중복 8개

## 근거

- [src/option.cc:170-233](../../src/option.cc#L170) — process_arguments
- [src/option.cc:214](../../src/option.cc#L214) — 소문자 illegal 문구
- [src/option.h:294](../../src/option.h#L294) — 값 누락 문구
