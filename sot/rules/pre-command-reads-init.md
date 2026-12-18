---
type: rule
title: pre-command 는 장부는 안 읽지만 init·env 는 읽는다
description: pre-command 는 -f 없이 돌지만 init 파일 오류에는 함께 실패한다. 매뉴얼과 다르다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli]
---

매뉴얼은 pre-command 가 장부도 init 도 읽지 않는다고 적지만, init 과 환경 변수는 명령을 고르기 전에 이미 읽는다. 그래서 init 이 깨져 있으면 `eval` 도 실패하고, 장부는 읽지 않으므로 장부가 깨져 있어도 `eval` 은 성공한다. pre-command 집합은 report.cc 의 PRECOMMAND 목록과 global 의 push/pop 이다.

## 함정

- Debug Command(매뉴얼의 설명 묶음)와 pre-command 는 같은 분류가 아니다. 예를 들어 `reload` 는 장부를 읽는다.
- 장부를 안 읽으므로 `eval` 금액의 commodity 자릿수·스타일은 식 안 금액에서만 배운다. 장부에 `$1.00` 이 있어도 `$1000 * 19%` 는 `$190` 이다([eval-percent](../../rust/tests/fixtures/numbers/eval-percent/), [display-zero](../../rust/tests/fixtures/numbers/display-zero/)).

## 강제 수단

- fixture: [pre-command-inputs](../../rust/tests/fixtures/cli/pre-command-inputs/) — `eval` 을 -f 없이·깨진 장부로·깨진 init 으로 3개

## 근거

- [src/report.cc:2317-2360](../../src/report.cc#L2317) — PRECOMMAND 목록
- [src/global.cc:340-348](../../src/global.cc#L340) — push/pop
- [src/global.cc:217-251](../../src/global.cc#L217) — pre-command 면 장부 생략
- [src/global.cc:81-83](../../src/global.cc#L81) — init 은 생성자에서 읽음
