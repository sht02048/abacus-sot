---
type: decision
title: fixture 는 /tmp/abacus-fx/ 에서 기록
description: fixture 는 고정 폴더 /tmp/abacus-fx/ 에서 기록한다. 오류에 절대 경로가 찍힌다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal, cli]
---

fixture 는 고정 폴더 `/tmp/abacus-fx/` 에서 기록한다. 오류 메시지에 장부 파일의 절대 경로가 찍혀서 기록 위치가 바뀌면 stderr 가 달라지기 때문이다. Rust 구현은 원본과 같은 방식(상대 경로도 절대 경로로 바꿔서)으로 경로를 찍는다.

## 함정

- 경로를 마스킹해서 비교하면 경로를 찍는 방식이 틀려도 테스트가 통과한다. 마스킹하지 않는다.
- 채점 환경은 `/tmp` 만 쓸 수 있다. 고정 폴더를 `/tmp` 아래에 두는 이유다.
- macOS 에서는 `/tmp` 가 `/private/tmp` 로 풀려 현재 폴더 경로가 달라진다. Rust 는 `$PWD` 가 같은 폴더를 가리키면 그 표기를 쓰고, fixture 러너는 `PWD=/tmp/abacus-fx` 를 넘긴다.

## 강제 수단

- fixture 러너가 입력 파일을 `/tmp/abacus-fx/` 로 복사한 뒤 그 폴더에서 실행한다(예정).
- fixture: [error-absolute-path](../../rust/tests/fixtures/cli/error-absolute-path/) — 상대 경로 `-f` 의 오류에 절대 경로가 찍히는지 고정

## 근거

- [src/global.cc:122](../../src/global.cc#L122) — 경로를 따옴표로 감싸 찍음
- 분석 D 후보 2 의 판단 항목
