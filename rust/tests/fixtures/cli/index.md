# cli fixture 목록

한 폴더 = 한 명령(`cmd`, 입력 파일, 선택 `env`·`stdin`, 기록된 `stdout`·`stderr`·`exit_code`). 여러 사례를 묶은 이름은 `<이름>/<사례>/` 아래에 사례 폴더를 둔다. `env` 가 있는 fixture 는 HOME·XDG_CONFIG_HOME 을 `/tmp/abacus-fx` 아래로 고정한다. `env` 가 없는 fixture 는 HOME 에 `.abacus`·`.abacusrc`·`.pricedb` 가 없다고 가정한다(기록 환경 HOME=/root, 빈 상태).

* basic - 정상 장부의 `bal`·`reg`·`print` 기본 사용 (사례: bal, reg, print) (관련 SoT: behavior-parity)
* version - `--version` 은 위치와 상관없이 배너를 찍고 exit 0 (사례: plain, after-command) (관련 SoT: out-of-scope)
* help - `--help`·`-h` 는 `man` 을 exec 하고 man 이 없으면 `execlp` 문구, exit 0 (사례: long, short) (관련 SoT: behavior-parity)
* exit-error-count - 파싱 오류 1·2·3·256·257 개 장부의 종료 코드(mod 256) (사례: one, two, three, n256, n257) (관련 SoT: exit-code-error-count)
* stop-at-first-bad-file - 첫 번째 깨진 파일에서 멈추고 뒤 `-f` 는 읽지 않음 (관련 SoT: parse-errors-collected)
* error-absolute-path - 상대 경로 `-f` 의 오류에 절대 경로가 찍힘 (관련 SoT: fixture-path)
* journal-input - `-f` 없음·`$HOME/.abacus`·`-f -`·빈 stdin·`/dev/stdin`·같은 파일 두 번 (사례: no-file, home-default, stdin-dash, stdin-empty, dev-stdin, file-twice) (관련 SoT: error-output-layout)
* unknown-names - 모르는 명령·모르는 옵션의 오류 문구 (사례: command, option) (관련 SoT: error-output-layout)
* option-lookup - 긴 옵션은 정확히 일치, 한 글자 긴 옵션은 첫 글자 분기 옵션으로 연결 (사례: a, f, S, ba, v) (관련 SoT: option-exact-and-single-letter)
* argv-tokens - `=`·짧은 옵션 묶음·`-`·`--`·음수 인자·불린 값·중복 옵션 (사례: glued-short, bundle-missing-value, single-dash, double-dash, negative-arg, unknown-with-value, bool-with-value, repeated-option) (관련 SoT: argv-token-rules)
* init-vs-cli-error - 같은 잘못된 값을 환경 변수·명령줄·`=` 형태로 줌: 초기화 접두어 대 맥락 줄 (사례: env, cli, cli-equals) (관련 SoT: error-output-layout)
* bad-option-value - `--columns abc` 와 `COLUMNS=abc` 의 Boost 변환 오류 문구 (사례: columns-cli, columns-env) (관련 SoT: error-output-layout)
* init-search-order - XDG → ~/.config → ~/.abacusrc → ./.abacusrc 중 처음 하나만 읽음 (사례: xdg, config, home, cwd) (관련 SoT: init-file-lookup)
* init-file-forms - `--init-file PATH` 만 유효하고 `--init-file=PATH`·`-i PATH` 는 무시됨 (사례: spaced, equals, short) (관련 SoT: init-file-lookup)
* init-file-errors - 없는 init·거래 든 init·잘못된 옵션 든 init (사례: missing, has-xact, bad-option) (관련 SoT: init-file-lookup)
* option-sources - 환경 변수 → init → 명령줄 순서, `--args-only`, 옛 이름, 빈 값·불린·모르는 이름 (사례: env-only, env-init, env-init-cli, args-only, legacy-file, legacy-init, env-init-file, env-file, env-file-empty, env-bool, env-unknown) (관련 SoT: option-source-order)
* pre-command-inputs - `eval` 은 장부 없이·깨진 장부로 성공하고 깨진 init 에는 실패 (사례: no-journal, bad-journal, bad-init) (관련 SoT: pre-command-reads-init)
* pre-commands - pre-command 의 결정적 출력과 Usage 오류(`parse`·`expr`·`args`·`query` 의 트리 출력은 포인터 주소가 들어가 제외) (사례: eval-no-arg, parse-usage, expr-usage, format, format-usage, period, period-usage, template, source-no-journal, push, pop-empty) (관련 SoT: pre-command-reads-init)
* debug-commands - 장부를 읽는 일반 명령인 `echo`·`reload` (사례: echo, reload, reload-no-journal) (관련 SoT: pre-command-reads-init)
* out-of-scope-cli - `python` 명령·`--import` 옵션을 받았을 때 (사례: python, python-no-journal, import-option) (관련 SoT: out-of-scope)
* python-directive - 장부 안 `python`·`import` 지시어는 파싱 오류, 종료 코드는 오류 개수 (관련 SoT: out-of-scope)
* repl - 명령이 없을 때 배너 후 stdin 줄마다 실행, `quit` 4글자, 옵션 새어 나감, 장부 오류 (사례: commands, single, no-journal, push-pop, option-leak, bad-journal) (관련 SoT: exit-code-error-count)
* script - `--script FILE` 정상·중간 실패·깨진 장부·남은 명령 인자 무시 (사례: ok, stops-on-error, bad-journal, ignores-command) (관련 SoT: exit-code-error-count)
* debug-options - `--debug x`·`--verify` 는 받아들이고 출력은 일반 실행과 같음 (사례: debug, verify) (관련 SoT: no-replicate-pathological)
* manual-names - 매뉴얼과 다른 옵션·명령 이름(`--effective-date` 없음, `--aux-date`·`--actual-dates`·`pricesdb`·`tags` 있음, `--add-budget` 대 `--unbudgeted`) (사례: effective-date, effective, aux-date, actual-dates, primary-date, add-budget, unbudgeted, pricesdb, pricedb, tags) (관련 SoT: runtime-over-manual)
* terminal - 비 tty 에서 색 꺼짐, `--force-color`, `COLUMNS` 환경 변수, `--force-pager` (사례: force-color, color-not-tty, columns-env, force-pager) (관련 SoT: register-column-widths)

제외: `--script` 에 없는 파일(끝나지 않음)과 `--trace` 비숫자(abort)는 만들지 않는다(관련 SoT: no-replicate-pathological). `-v`/`--verbose` 는 stderr 로그에 경과 시간이 들어가 결정적이지 않아 만들지 않는다.
