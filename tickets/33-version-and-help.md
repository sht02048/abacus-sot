상태: 닫힘
의존: 02

# 33 --version 과 --help

## 포팅 전 동작

fixture(모두 `rust/tests/fixtures/cli/` 아래):
- `version/` — `--version` 단독, 명령 뒤의 `--version`(위치 무관, 장부를 읽기 전에 exit 0)
- `help/` — `--help`, `-h`: `man 1 abacus` 를 exec 하고, man 이 없는 Debian 기록 환경에서는 stderr 에 `execlp` 문구, exit 0

원본 근거:
- src/global.h:178-199 — 버전 배너 문구, :235-239 — version 옵션
- src/global.cc:497-515 — visit_man_page(fork 후 자식이 `man` exec, 부모는 0으로 끝남)
- src/global.cc:554 — 조기 스캔의 `--help`/`-h`

## 목표

- `--version` 은 처리되는 즉시 배너를 stdout 에 찍고 exit 0. 배너 문구는 원본 상수 그대로.
- `-v` 는 version 이 아니라 verbose 다(티켓 31).
- `--help`·`-h` 는 원본처럼 `man 1 abacus` 를 실행한다. 실행할 수 없으면 stderr 에 `execlp: man: No such file or directory` 를 찍고 exit 0. 채점 환경에 man 이 없으므로 이 문구가 정답이다.

## 합격 기준

- `version/`, `help/` 의 모든 사례가 stdout·stderr·exit_code 일치.
- `scripts/check.sh` 통과.

## 참조 SoT

- sot/rules/out-of-scope.md
- sot/rules/behavior-parity.md
- sot/decisions/fixtures-recorded-on-linux.md

## 메모

- `version/`·`_smoke/version` 통과. `--version` 은 옵션이 처리되는 그 자리에서(명령 뒤, init·환경 변수 안이어도) 배너를 찍고 exit 0.
- `help/` 는 원본처럼 `man 1 abacus` 를 실제로 실행한다. man 이 없는 환경(채점 환경, `PATH` 에 man 이 없을 때)에서는 통과하고, man 이 있는 맥에서는 man 의 출력이 달라 로컬 하네스에서 실패한다. `PATH=/nonexistent` 로 하네스 바이너리를 돌려 통과를 확인했다.
