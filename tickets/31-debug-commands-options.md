상태: 닫힘
의존: 01, 02

# 31 디버그 명령(echo·reload)과 디버그 옵션(--debug·--verify·--trace·--verbose)

## 포팅 전 동작

fixture(모두 `rust/tests/fixtures/cli/` 아래):
- `debug-commands/` — `echo`, `reload`(일반 명령이라 장부를 읽음), 장부 없는 `reload`
- `debug-options/` — `--debug x`, `--verify` 는 받아들이고 출력은 일반 실행과 같음

원본 근거:
- src/report.cc:2206-2310 — COMMAND 목록(echo, reload, select 등)
- src/report.cc:1559-1580 — reload_command, source_command, echo_command
- src/global.cc:538-560 — handle_debug_options(정확한 토큰 비교로 `--verbose`/`-v`, `--debug`, `--trace`, `--verify` 를 조기 처리)

## 목표

- `echo` 는 첫 인자만 찍는다(원본 동작 그대로), `reload` 는 장부를 다시 읽고 출력이 없다.
- `--debug`, `--verify`, `--trace N`, `--verbose`, `-v` 는 `Illegal option` 없이 받아들인다. 로그 내용(경과 시간이 들어간 `[INFO]` 줄 등)은 맞추지 않는다.
- `--trace` 에 숫자가 아닌 값을 준 abort 는 재현하지 않는다.

## 합격 기준

- `debug-commands/`, `debug-options/` 의 모든 사례가 stdout·stderr·exit_code 일치.
- `scripts/check.sh` 통과.

## 참조 SoT

- sot/decisions/no-replicate-pathological.md
- sot/rules/pre-command-reads-init.md
- sot/terms/debug-command.md

## 메모

- 합격 기준 fixture 는 모두 통과. 인자 없는 `echo` 는 원본처럼 `Error: Too few arguments to function`(exit 1).
- `-v`·`--verbose`·`--trace N` 의 로그 줄(`[INFO]`·`[TRACE]`, 경과 시간 포함)은 찍지 않는다(목표 밖).
