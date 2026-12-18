---
type: decision
title: 비정상 종료 동작은 재현하지 않음
description: --script 에 없는 파일(무한 대기), --trace 비숫자(abort)는 재현하지 않는다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli]
---

`--script` 에 없는 파일을 주면 원본은 끝나지 않고, `--trace` 에 숫자가 아닌 값을 주면 원본은 abort 로 끝난다(맥 exit 134). Rust 는 이 둘을 재현하지 않는다. 명령당 10초 제한 때문에 무한 대기는 테스트로 쓸 수 없고, abort 문구와 종료 상태는 표준 라이브러리·OS 에 따라 달라서 비교 대상이 되기 어렵다.

## 함정

- 재현하지 않을 뿐 옵션 자체는 받아야 한다. `Illegal option` 이 나오면 안 된다.

## 강제 수단

- fixture 를 만들지 않는다. 이 두 경우는 fixture 목록에서 제외한다.

## 근거

- [src/main.cc:109-123](../../src/main.cc#L109) — --script 읽기 루프
- [src/global.cc:538](../../src/global.cc#L538) — 조기 옵션 처리(handle_debug_options)
- 분석 D 후보 9, 15
