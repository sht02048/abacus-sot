상태: 닫힘
의존: 01, 02, 03, 04

# 30 pre-command (eval·parse·expr·format·period·args·query·template·source·push·pop)

## 포팅 전 동작

fixture(모두 `rust/tests/fixtures/cli/` 아래):
- `pre-command-inputs/` — `eval` 은 `-f` 없이·깨진 장부로 성공하고, 깨진 init 에는 init 오류로 실패
- `pre-commands/` — `eval`(인자 없음), `format`, `period`, `template`, `push`, 빈 스택 `pop`(Assertion 문구), `source`(장부 없음), `parse`·`expr`·`format`·`period` 의 Usage 오류

원본 근거:
- src/report.cc:2317-2360 — PRECOMMAND 목록(args, eval, expr, format, generate, parse, period, query, script, source, template)
- src/global.cc:340-348 — 전역 push/pop, src/global.h:116-130 — push_report/pop_report(빈 스택 assert)
- src/global.cc:217-251 — pre-command 면 장부 읽기 생략, :81-83 — init·env 는 생성자에서 이미 읽음
- src/precmd.cc:105-240 — parse_command(expr 와 같음), eval_command, format_command, period_command, query_command(args 와 같음)
- src/draft.cc:649 — template_command
- src/report.cc:1559-1580 — reload/source/echo

## 목표

- pre-command 는 장부를 읽지 않고 실행하지만, 환경 변수와 init 파일은 일반 명령과 같이 먼저 처리한다(init 오류면 실패).
- `eval`·`format`·`period`·`template` 의 출력 형식, 인자 없을 때의 `Usage: <이름> TEXT` 오류(`expr` 는 `parse` 이름으로 찍힘)를 원본과 같게 한다.
- `parse`·`expr`·`args`·`query` 는 식 트리를 찍을 때 노드의 메모리 주소가 들어가서 비교할 수 없다. 주소 줄을 뺀 나머지 절(입력 인자, Context, Input expression, Text as parsed, Calculated value)의 형식을 맞추고, 주소 자리는 같은 폭의 16진수로 찍는다. 이 부분은 fixture 가 없다.
- `generate` 는 원본 난수 생성기에 의존해 결과를 맞출 수 없다. 명령 이름은 받아들이되 출력 일치는 목표가 아니다.
- 빈 스택 `pop` 은 원본의 Assertion 문구와 exit 1 을 그대로 낸다.

## 합격 기준

- `pre-command-inputs/`, `pre-commands/` 의 모든 사례가 stdout·stderr·exit_code 일치.
- `scripts/check.sh` 통과.

## 참조 SoT

- sot/rules/pre-command-reads-init.md
- sot/rules/init-file-lookup.md
- sot/rules/error-output-layout.md
- sot/rules/format-string-language.md
- sot/terms/pre-command.md
- sot/terms/period-expression.md
- sot/terms/value-expression.md
- sot/terms/debug-command.md

## 메모

- 합격 기준 fixture 는 모두 통과. `parse`·`expr`·`args`·`query`·`format`·`period`·`template` 은 맥 원본과 주소 칸만 빼고 같게 나오는 것을 확인했다(여러 입력).
- `generate` 는 이름만 받아들이고 아무것도 찍지 않는다(원본은 난수 거래를 찍음, 목표 밖).
- 트리 덤프의 참조 수 `(N)` 은 늘 1 로 찍는다. 원본도 흔한 경우 1 이다.
