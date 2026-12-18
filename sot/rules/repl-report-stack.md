---
type: rule
title: REPL·script 줄은 report 사본에서 돈다
description: 줄마다 report 를 복사해 쓰고 버리므로 report 옵션은 다음 줄로 안 새지만, 전역 상태를 바꾸는 옵션은 남는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T00:30:00+09:00 }
tags: [cli]
---

REPL 과 `--script` 의 줄은 `execute_command_wrapper(at_repl)` 로 돈다. 줄을 시작할 때 report 를 복사해 스택에 올리고, 끝나면(오류여도) 내린다. 줄 옵션은 그 사본의 report → session 순으로 찾고(global 은 없음), 장부는 다시 읽지 않는다.

## 함정

- report 옵션 값은 버려져도 `--date-format` 처럼 normalize 때 전역 상태를 바꾸는 옵션은 다음 줄에도 남는다([repl/option-leak](../../rust/tests/fixtures/cli/repl/option-leak/)). 명령 없이 옵션만 있는 줄은 normalize 를 안 거쳐 아무것도 안 남긴다([repl/push-pop](../../rust/tests/fixtures/cli/repl/push-pop/)).
- `push` 는 현재 report 의 사본을 현재 것 *아래* 에 넣고, 질의 인자는 그 사본에만 적용한다. 줄이 끝나 현재 것을 내리면 그 사본이 드러난다.
- 스택이 빈 `pop` 은 원본 assert 문구로 실패한다([pre-commands/pop-empty](../../rust/tests/fixtures/cli/pre-commands/pop-empty/)).
- 비 tty stdin 에서는 프롬프트가 없고, 줄 앞 4글자가 `quit` 이면(예: `quitx`) 끝난다([repl/commands](../../rust/tests/fixtures/cli/repl/commands/)).
- script 는 첫 실패 줄에서 멈추고 exit 1, REPL 은 줄 오류를 찍기만 하고 끝에 0 이다.

## 강제 수단

- fixture: [repl](../../rust/tests/fixtures/cli/repl/), [script](../../rust/tests/fixtures/cli/script/)

## 근거

- [src/global.cc:283-300](../../src/global.cc#L283) — 줄마다 push_report/pop_report
- [src/global.h:116-130](../../src/global.h#L116) — push_report/pop_report, push_command
- [src/main.cc:109-180](../../src/main.cc#L109) — script 루프와 REPL 루프
