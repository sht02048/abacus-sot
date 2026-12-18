---
type: rule
title: 파싱 오류는 모아 보고하고 리포트를 내지 않는다
description: 파싱 오류는 줄마다 잡아 계속 진행하고, 끝에 오류가 있으면 리포트 없이 종료한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal, cli]
---

장부 파싱 중 오류가 나면 그 줄이나 거래만 버리고 다음 최상위 줄부터 이어서 읽는다. 오류는 나오는 즉시 stderr 에 찍고 개수를 센다. 파일을 다 읽었을 때 오류가 하나라도 있으면 명령의 stdout 은 비어 있다. 첫 오류에서 멈추는 구현은 두 번째 이후 오류와 종료 코드에서 틀린다.

## 함정

- 오류가 난 거래 안의 나머지 들여쓴 줄은 조용히 건너뛴다(error_flag). 들여쓰지 않은 줄에서 풀린다.
- 오류가 난 파일 다음의 `-f` 파일은 읽지 않는다.

## 강제 수단

- fixture: [multi-errors](../../rust/tests/fixtures/journal/multi-errors/) — 불균형 2건 누적, stdout 없음
- fixture: [multi-errors-skip-rest](../../rust/tests/fixtures/journal/multi-errors-skip-rest/) — 오류 거래의 나머지 줄 무시
- fixture: [stop-at-first-bad-file](../../rust/tests/fixtures/cli/stop-at-first-bad-file/) — 깨진 파일 뒤 `-f`

## 근거

- [src/textual.cc:47-85](../../src/textual.cc#L47) — try/catch 루프와 오류 개수
- [src/textual.cc:240-258](../../src/textual.cc#L240) — error_flag 리셋과 건너뛰기
- [src/textual.cc:391-392](../../src/textual.cc#L391) — 오류가 있으면 error_count 던짐
