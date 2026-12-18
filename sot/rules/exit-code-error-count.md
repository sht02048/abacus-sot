---
type: rule
title: 종료 코드는 0, 1, 또는 파싱 오류 개수
description: 성공 0, 일반 오류 1, 장부 파싱 오류면 오류 개수의 하위 8비트가 종료 코드다.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal, cli]
---

일반 예외(옵션·명령·파일 없음, 리포트 단계 오류)는 1 로 끝난다. 장부 파싱 오류는 std::exception 이 아닌 error_count 로 올라가 main 이 그 개수를 그대로 종료 상태로 쓴다. 그래서 종료 코드는 오류 개수의 하위 8비트이고, 오류가 256 개면 0 이다. 오류가 있으면 무조건 1 을 돌려주는 구현은 틀린다.

## 함정

- 경고(strict 등)는 개수에 들어가지 않는다.
- init 파일 안 옵션 오류도 장부 오류 형식이라 개수 규칙을 따른다.
- Rust 는 `std::process::exit(count as i32)` 를 쓰면 Unix 의 하위 8비트 절단이 원본과 같다.

## 강제 수단

- fixture(예정): exit-error-count — 오류 1·2·3·256·257 개 장부의 종료 코드. 참고 `abacus-lab/D/bad.dat`, `bad4.dat`, `bad256.dat`, `bad257.dat`
- fixture(예정): exit-report-error — 리포트 단계 오류(잘못된 `-p`)는 1. 참고 `abacus-lab/B/t44_period_cmd.dat`

## 근거

- [src/main.cc:187-196](../../src/main.cc#L187) — status = error_count
- [src/error.h:92-101](../../src/error.h#L92) — error_count 는 std::exception 아님
- [src/global.cc:283-300](../../src/global.cc#L283) — std::exception 만 잡아 1
- [src/textual.cc:391-392](../../src/textual.cc#L391) — 오류 개수와 함께 throw
