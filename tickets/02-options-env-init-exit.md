상태: 닫힘
의존: 01, 03

# 02 옵션·환경 변수·init 파일·종료 코드

## 포팅 전 동작

fixture(모두 `rust/tests/fixtures/cli/` 아래):
- `option-lookup/` — 긴 옵션 정확 일치와 한 글자 긴 옵션(`--a`, `--f`, `--S`, `--v`), 접두어(`--ba`) 거부
- `argv-tokens/` — `=` 값, 짧은 옵션 묶음, `-`, `--`, 음수 인자, 불린 옵션의 `=값`, 중복 옵션
- `unknown-names/`, `bad-option-value/`, `init-vs-cli-error/` — 오류 문구와 맥락 줄, 초기화 단계 접두어
- `option-sources/` — 환경 변수 → init → 명령줄 적용 순서, `--args-only`, 옛 이름(`ABACUS`, `ABACUS_INIT`), `ABACUS_INIT_FILE`, 빈 값, 불린, 모르는 이름
- `init-search-order/`, `init-file-forms/`, `init-file-errors/` — init 파일 탐색 순서, `--init-file` 세 형태, 없는 init·거래 든 init·잘못된 옵션 든 init
- `journal-input/`, `error-absolute-path/` — `-f` 없음, `$HOME/.abacus`, `-f -`, `/dev/stdin`, 같은 파일 두 번, 절대 경로 오류
- `exit-error-count/`, `stop-at-first-bad-file/` — 종료 코드 = 파싱 오류 개수(mod 256), 첫 깨진 파일에서 멈춤
- `terminal/` — 비 tty 색 끔, `--force-color`, `COLUMNS`, `--force-pager`
- `manual-names/` — 매뉴얼과 다른 옵션·명령 이름
- `basic/` — 정상 장부의 기본 실행

원본 근거:
- src/main.cc:51-223 — 진입, 조기 argv 스캔, 명령 실행, 종료 코드(:191 초기화 예외, :192-195 status = 오류 개수)
- src/global.cc:58-84 — 생성자 순서(env → init → 명령줄)
- src/global.cc:128-163 — read_init 탐색 순서, :111-124 init 안 거래 금지
- src/global.cc:405-433 — read_environment_settings, 옛 환경 변수 이름
- src/global.cc:176-188 — report_error(stdout flush, 맥락 줄, `Error: `)
- src/global.cc:283-300 — execute_command_wrapper(std::exception 만 잡아 1)
- src/global.cc:538-560 — handle_debug_options·조기 스캔(정확한 토큰만)
- src/option.cc:20-44 — find_option, :119-146 process_environment, :170-233 process_arguments
- src/option.h:294-448 — OPT_ 매크로(한 글자 이름 일치), `No argument provided for --<긴 이름>`
- src/error.h:92-101 — error_count, src/textual.cc:392 — 오류 개수 throw
- src/session.cc:88-127, :208-226 — 기본 장부·가격 DB, stdin 장부
- src/report.cc:1588 report_t::lookup_option, src/global.cc:331 global_scope_t::lookup_option — 옵션 표와 `OPT_ALT` 별칭
- src/report.cc:123-135, :311-324, src/report.h:1068-1088 — 색·pager·열 폭

## 목표

Rust 바이너리가 원본과 같은 옵션 해석·환경 변수·init 파일·오류 출력·종료 코드를 갖는다.
- 옵션 표는 lookup_option 에서 옮기고 `OPT_ALT` 별칭을 빠짐없이 넣는다. 접두어 자동 매칭은 쓰지 않고 "정확 일치 + 한 글자 별칭"만 둔다.
- 적용 순서는 환경 변수 → init 파일 → 명령줄. init 은 처음 발견한 하나만 읽고, `--init-file` 은 조기 스캔에서 띄어 쓴 형태만 인식한다.
- 오류 출력은 맥락 줄 + `Error: `, 초기화 단계는 `Exception during initialization: `. 경로는 절대 경로로 찍는다. 오류 문자열 상수는 한 모듈에 모은다.
- 종료 코드는 성공 0, 일반 오류 1, 파싱 오류면 오류 개수(`std::process::exit(count as i32)`로 하위 8비트 절단).
- 열 폭은 `--columns` → `COLUMNS` → stdin 터미널 폭 → 80. 비 tty 면 색·pager 를 끈다.

## 합격 기준

- 위 fixture 폴더의 모든 사례에서 stdout·stderr·exit_code 가 기록과 바이트 단위로 같다(`env` 가 있으면 그 환경으로, 없으면 TZ=UTC LANG=C, cwd=/tmp/abacus-fx).
- `scripts/check.sh` 통과.

## 참조 SoT

- sot/rules/option-exact-and-single-letter.md
- sot/rules/argv-token-rules.md
- sot/rules/option-source-order.md
- sot/rules/init-file-lookup.md
- sot/rules/error-output-layout.md
- sot/rules/exit-code-error-count.md
- sot/rules/parse-errors-collected.md
- sot/rules/register-column-widths.md
- sot/decisions/fixture-path.md
- sot/decisions/runtime-over-manual.md
- sot/terms/environment-variable-option.md
- sot/terms/init-file.md
- sot/terms/journal-file.md

## 메모

- 통과(이 티켓 fixture 70개 중): 28개. 남은 42개는 모두 stdout 차이뿐이고 stderr·exit_code 는 맞는다. bal/reg/print 출력(04·11·12·13), REPL 배너(`option-lookup/v`, 32·33), pager 출력(`terminal/force-pager`, 04)이 들어오면 판정한다. 옵션 흐름(env → init → 명령줄, init 탐색 순서, `--args-only`, 옛 이름, 빈 `ABACUS_FILE`, `-f` 덮어쓰기)은 `rust/src/options/tests.rs` 단위 테스트로 확인했다.
- 전체: cli 38/106(15 → 38), journal 25/59, reports 5/140(2 → 5). 이전에 통과하던 fixture 는 그대로 통과한다(`pre-commands/source-no-journal`·`script/bad-journal` 이 깨지지 않도록 `source` pre-command 와 `--script` 의 장부 읽기는 넣었다).
- 옵션 187개(global 11, session 26, report 150)를 원본 `lookup_option` 순서 그대로 등록했다. 별칭(`OPT_ALT`)·한 글자(`OPT_`/`OPT_CH`)도 같은 표에서 나온다.
- 아직 없는 것(해당 티켓 몫): `--script` 줄 실행과 REPL(32), `--version`·`--help`(33), `--options` 출력·출력 스트림·pager 실행(04), 명령 실행(각 명령 티켓). `--master-account`·`--day-break`·`--time-round`·`--lot-matching` 은 장부 쪽 필드가 없어 값만 저장한다.
- 질문: 원본은 stdin 터미널 폭을 ioctl 로 읽는데 C 연결이 금지돼 있다. 임시 선택: stdin 이 터미널일 때만 `stty size` 를 실행해 열 수를 읽는다. fixture 는 stdin 이 파이프라 80 으로 떨어져 영향이 없다.
- 질문: `--bold-if`·`--group-by`·`--revalued-total` 은 원본에서 옵션 처리 때 식을 파싱해 문법 오류가 그 자리에서 난다. 임시 선택: 문자열만 저장하고 파싱은 사용하는 티켓(10)에 맡긴다.
