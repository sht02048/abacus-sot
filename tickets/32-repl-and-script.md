상태: 닫힘
의존: 01, 02

# 32 REPL(명령 없을 때)과 --script FILE

## 포팅 전 동작

fixture(모두 `rust/tests/fixtures/cli/` 아래, REPL 은 `stdin` 파일로 줄을 넣음):
- `repl/` — 배너 후 줄마다 실행(`#`·빈 줄 건너뜀, 앞 4글자 `quit` 이면 끝), 줄 오류는 찍기만 하고 exit 0, push/pop, 줄 옵션이 다음 줄로 새는 경우, 장부 없음(exit 1), 깨진 장부(오류 개수)
- `script/` — 정상 스크립트, 중간 실패에서 멈추고 exit 1, 깨진 장부(오류 개수), 남은 명령 인자 무시
- `option-lookup/v` — `--v` 는 verbose 로 연결돼 명령 없음 → REPL 배너

원본 근거:
- src/main.cc:109-123 — `--script` 읽기 루프(첫 실패에서 멈춤)
- src/main.cc:126-180 — REPL(배너, 장부 읽기, 줄 실행), :169 `quit` 4글자 비교
- src/global.cc:166-169 — prompt_string, :283-300 — 줄마다 push_report/pop_report

## 목표

- 남은 인자 명령이 없으면 stdout 에 버전 배너를 찍고 장부를 읽은 뒤 stdin 을 줄마다 실행한다. 비 tty stdin 에서는 프롬프트를 찍지 않는다(Debian 기록에서 확인).
- 줄마다 리포트 상태를 push/pop 하되, 전역 상태를 바꾸는 옵션(예: `--date-format`)은 원본처럼 다음 줄에 남는다.
- `--script FILE` 은 장부를 읽은 뒤 줄마다 실행하고 첫 실패에서 exit 1. 남은 명령 인자는 무시한다.
- `--script` 에 없는 파일(원본은 끝나지 않음)은 재현하지 않는다.

## 합격 기준

- `repl/`, `script/`, `option-lookup/v` 의 모든 사례가 stdout·stderr·exit_code 일치.
- `scripts/check.sh` 통과.

## 참조 SoT

- sot/rules/exit-code-error-count.md
- sot/rules/error-output-layout.md
- sot/decisions/no-replicate-pathological.md
- sot/terms/repl.md

## 메모

- 합격 기준 fixture 는 모두 통과. 맥 원본과 push(질의 인자·옵션)/pop, 따옴표·백슬래시 분리, `quit` 접두, 주석 줄을 섞은 REPL·script 입력으로 출력이 같은 것을 확인했다.
- 줄 옵션은 report → session 순으로 찾는다(`REPL_SCOPES`, 원본 `read_command_arguments(report(), …)`).
- 재현하지 않은 것: `--script` 에 없는 파일(원본은 끝나지 않음, 여기서는 빈 스크립트로 보고 0), 스택이 빈 상태에서 REPL·script 의 `pop`(Linux 원본은 assert, 맥 원본은 segfault; 여기서는 그 줄만 assert 문구로 실패), readline 의 `!` 기록 확장.
