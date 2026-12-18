# rust/ 구조

std 만 쓴다(외부 crate·C 연결 금지). 동작의 정답은 `tests/fixtures/` 기록이다.

## 모듈 지도

| 모듈 | 책임 | 원본 |
|---|---|---|
| `bigint.rs` | 부호 있는 임의 정밀도 정수(u32 limb, Knuth 나눗셈, gcd, 10의 거듭제곱, 비트 이동) | GMP mpz |
| `rational.rs` | 기약 분수 `Rational`. `roundto`(10진 half-away), `truncate`, `floor`/`ceil`, `to_fixed`(표시용 이진 근사 → half-even) | GMP mpq, MPFR 출력 |
| `cursor.rs` | 바이트 커서(peek/get/unget, `peek_next_nonws`, `READ_INTO` 의 `read_into`) | istream 파싱 습관 |
| `commodity.rs` | `Commodity` 핸들, 스타일·상태 플래그 상수, 기호 파싱·따옴표 규칙, 전역 `decimal_comma_by_default`·`time_colon_by_default` | commodity.cc |
| `annotate.rs` | lot `Annotation`(price/date/tag/value_expr + 플래그), 파싱·출력, `KeepDetails`, `Commodity::strip_annotations` | annotate.cc |
| `amount.rs` | `Amount`: 정밀도 산술(+−×÷, `%`), 반올림 세 종류, `is_zero`, reduce/unreduce, `value()`(-V/-X), annotate/strip | amount.cc |
| `amount_parse.rs` | `Amount::parse`(구두점 판정·오류 문구·정밀도/스타일 학습), `parse_conversion`, `C`/`D`/`format` 지시어 도우미 | amount.cc, textual_directives.cc |
| `amount_print.rs` | `format_quantity`(자릿수·뒤쪽 0·천단위·소수점 쉼표·time colon), `Amount::print(flags)` | amount.cc 출력부 |
| `pool.rs` | 스레드 로컬 commodity pool: 생성·조회·alias, lot 인터닝과 근사 매칭, `exchange`(@/@@ → lot), `P` 줄 파싱, `-X A=…` 가격식 | pool.cc |
| `history.rs` | 가격 그래프(`History`), `PricePoint`, `Commodity::find_price`(이웃 한 단계 / 4-ary heap Dijkstra), `map_prices` | history.cc |
| `balance.rs` | `Balance`(commodity 별 합), `compare_by_commodity` 표시 순서, value/strip/곱·나눗셈, `print_columns`(열 맞춤 출력) | balance.cc 핵심 |
| `datetime.rs` | `Date`(1970 기준 일수, 월 연산은 월말 고정), `DateTime`(초), `--now`(`set_epoch`), `year` 지시어 연도, glibc식 `strptime`/`strftime`, 형식 목록·왕복 검증·연도 추론(`parse_date`), 달력 라이브러리 오류 문구(`checked_date`) | times.cc 앞부분 |
| `times.rs` | 기간 식: `DateInterval::parse`(lexer·`determine_when`·since/until/in/this/next/last/every), `DateSpecifier`/`DateRange`/`DateDuration`(`find_nearest`), `start_of_week`·`day_of_period` 전역 | times.cc 기간 파서 |
| `error.rs` | `Error { msg }`, 스레드 로컬 오류 맥락(`add_error_context`/`error_context`), `line_context`(caret), `source_context`(`> ` 인용), `file_context`, `warning` | error.cc |
| `regex.rs`·`mask.rs` | std 만 쓴 역추적 정규식(코드포인트 단위, 대소문자 무시, 캡처), `Mask`(질의용 icase)·`Mask::glob`(include) | mask.cc |
| `unistring.rs` | `mk_wcwidth` 표 그대로(`wcwidth`, 제어 문자 -1 이 합에서 1 을 뺌), `raw_width`/`width`(ANSI 제외)/`length`(코드포인트), `extract_by_width`(넓은 문자 경계 `.` 채움), `strip_ansi`, `justify` | unistring.h, wcwidth.cc |
| `value.rs` | `Value`(Null/Bool/Date/DateTime/Integer/Amount/Balance/String/Mask/Sequence/Scope/Expr): 산술·비교·`to_boolean`·`to_string`·`dump`(식 출력용 `{금액}`)·`print`(열 맞춤) | value.cc 핵심 |
| `expr/` | 값 식: `token`(lexer), `parser`(우선순위 하강), `op`(노드·`print`·`op_context`), `eval`(`Env` 스코프 체인·`calc`·lambda·`define`), `builtins`(post/xact/account/전역 함수 이름표), `Expr`(원문+트리, 첫 `calc` 에 compile) | token.cc, parser.cc, op.cc, expr.cc |
| `query.rs` | 보고 질의 → 식 트리(`Query::new(args, multiple_args).parse(subexpr)`), `sections`(show/only/bold/for) | query.cc |
| `journal/` | `Journal`(arena: `accounts`·`posts`·`xacts`, 목록 `xact_list`·`auto_xacts`·`period_xacts`), `item`(상태·날짜·메모·태그 `Metadata`·`Position`), `account`, `post`(플래그·날짜 규칙), `xact`(`XactKind::Plain/Auto/Period`, `item_context`, `magnitude`), `finalize`(null 추론·2통화 가격·fixated·exchange·균형·`verify`), `auto`(`add_xact`·`extend_xact`·자동 거래 적용·태그 검사·`parse_item_tags`), `lots`(`--lot-matching` fifo/lifo: 매도 posting 을 이전 lot 으로 나눔, finalize 의 exchange 직전) | journal.cc, xact.cc, item.cc, post.cc, account.cc, metadata.cc |
| `textual/` | 장부 파서: `mod`(줄 읽기·BOM/공백·줄 첫 글자 분기·오류 출력과 개수·`read_journal_file`), `timelog`(`i`/`I`/`o`/`O` → 경과 초 posting 거래, `--day-break` 자정 분할, `--time-round`, 파일 끝 열린 check-in 은 now 에 check-out; 21바이트 clock 줄은 원본의 재사용 줄 버퍼에 남은 앞 줄 글자를 계정으로 읽으므로 `LineBuffer` 로 흉내), `directives`(account/commodity/payee/tag/apply/end/include/assert/check/eval/option/legacy A·C·D·N·P·Y), `xacts`(거래 머리줄·posting·cost·assertion/assignment·자동/주기 거래) | textual*.cc |
| `options/` | 옵션 레지스트리: `table`(원본 `lookup_option` 세 개를 순서 그대로 옮긴 표·`is_eq`·`OPT`/`OPT_ALT`/`OPT_`/`OPT_CH` 매칭), `mod`(`Options` 상태 `handled`/`value`/`source`, `MergedExpr`, 이름→id), `handlers`(`Session::option_on` = 원본 `DO()`/`DO_()` 본문, `OTHER(..).on` 연쇄), `process`(`find_option`·argv·환경 변수·장부 `--opt` 줄), `formats`(기본 형식 문자열) | option.cc/h, report.h, session.h, global.h |
| `session/` | `Session` = global scope + session + 최상위 report 를 하나로: `init`(env → init 파일), `read`(`read_journal_files`: `~/.abacus`·price db·`-f` 차례 읽기, `Failure`), `normalize`(`normalize_options`: 색·pager·열 폭·`--period`·`--meta` 등) | global.cc, session.cc, report.cc 앞부분 |
| `period.rs` | `DateInterval` 의 `stabilize`·`find_period`·`within_period`·`increment`(`++`)·`inclusive_end` | times.cc 1704-2105 |
| `format/` | format 문자열 엔진: `mod`(`Format::parse`/`parse_with`(`%$N` 템플릿)·`calc`, 단축 글자 표, `%{}` 를 `justify(scrub(..))`/`ansify_if` 로 감싸기, min/max 는 코드포인트), `truncate`(`truncate(s, width, abbrev_len)`, `--truncate` 전역 스타일, ABBREVIATE 산식) | format.cc |
| `report/` | 보고 실행: `mod`(`Report` = 옵션 참조 + posting/account `xdata`(`PostX`·`AccountX`, `POST_EXT_*`·`ACCOUNT_EXT_*`), `option_expr`·`value_expr` 캐시, `display_value`), `functions`(report scope 함수: `justify`·`scrub`·`ansify_if`·`truncated`·`display_*`·`options`·옵션 값), `scoped`(xdata 를 쓰는 posting/account 함수: `total`·`count`·`payee_changed`·`depth_spacer`·`partial_account`…), `chain`(`PostHandler` 사슬 조립 `chain_post_handlers`/`chain_pre_post_handlers`, limit/only/display `FilterPosts`, `CalcPosts`, `DisplayFilterPosts`, `pass_down_posts`, `posts_report`/`posts_report_quick`), `filters`(`SortPosts`·`SortXacts`·`TruncateXacts`(head/tail)·`CollapsePosts`(-n/--depth)·`RelatedPosts`, 생성 posting 은 `handle_value`/`handle_value_with_total`, 임시 계정 `create_temp_account`/`create_detached_account`), `subtotal`(`Subtotals`+`SubtotalPosts`·`IntervalPosts`(--exact·--empty 빈 기간 `<None>`·--align-intervals·-b/-e 앞뒤 빈 기간)·`DayOfWeekPosts`(--dow)·`ByPayeePosts`(--by-payee)), `revalue`(`ChangedValuePosts`: register 의 `<Revalued>`·중간 가격 날짜, `<Adjustment>`/`<Revalued>` 공유 계정), `transfer`(`TransferDetails`: --date·--account·--payee·--pivot·--pivot-only; 거래 복사본은 원본처럼 posting 목록이 비어 시작), `sort`(`SortOrder<PostId|AccountId>` 키 캐시·`sort_value_is_less_than`·libstdc++ `stable_sort` 복제), `lists`(`ReportAccounts`·`ReportPayees`·`ReportTags`·`ReportCommodities`), `stats`(`ReportStatistics`: 바깥 체인만, 하루당 posting 수는 `%.2g`), `posts`(`FormatPosts`, `%/` 분할), `accounts`(account 합계, `FormatAccounts`·`accounts_report`), `print`(`PrintXacts`, `--raw` 은 원본 파일의 `beg_pos..end_pos` 바이트), `prices`(prices/pricedb 의 `commodities_report`: 가격 이력을 commodity 마다 합성 거래로 만들어 전체 사슬에 날짜순으로 흘림, 상태 술어를 뺀 `--limit`, `--latest`·`--period`·`--both-directions`; `pricemap` 은 `History::graphviz`), `equity`(`PostsAsEquity`: `--equity`/`equity` 명령, subtotal 을 `Opening Balances` 거래 하나로, 분리된 `Equity:Opening Balances` 계정에 통화별 반대 금액), `budget`(`BudgetPosts`·`ForecastPosts`: 주기 거래 posting 마다 기간 사본을 들고 `Budget transaction`/`Forecast transaction` 을 만듦. budget 은 posting 날짜까지 밀린 기간을 채우고 예산 계정의 하위 계정 posting 을 `Report::set_reported_account` 로 그 계정에 붙임; `PostX::account` 가 calc·subtotal·`account` 함수에 쓰임), `emacs`(`FormatEmacsPosts`: emacs/lisp S-식, 날짜는 UTC 자정의 초), `xml`(`FormatPtree`: boost ptree 를 흉내 낸 작은 `Node` 트리와 쓰기 규칙(빈 요소 `<x/>`, 공백만 있는 글은 `&#32;`), 계정 id 는 arena 번호), `select`(`select` 질의: `select_re` 를 손으로 옮긴 절 분리, 열 식을 `split_cons` 로 나누고 `account`/`amount`/`total` 을 `display_*` 로 바꿔 format 문자열 생성, 열 폭 재계산, where/display/collect/group by → limit/display/amount/group-by), `draft`(`xact`/`entry`/`draft`: 인자 → `XactTemplate`, `lookup_probable_account` 점수로 과거 거래 찾기, 원본 post 복사 생성자처럼 `amount_expr`·`given_cost`·`payee` 는 빼고 복사, `add_xact` 후 `chain::xact_report` 로 print), `lookup`(`lookup_probable_account`: payee 퍼지 점수(ICU 빌드처럼 대소문자 구분)와 상위 5개 거래의 계정 사용 점수), `csvread`(`CsvReader`: 머리줄 → 열 종류, 원본 istream 의 eof/fail 플래그까지 흉내 낸 필드 읽기, 행 → 두 posting 거래), `convert`(`convert FILE`: --invert, UUID/SHA-1 중복 건너뛰기, payee uuid·account 매핑, --auto-match, `add_xact` 후 `PrintXacts`), `anon`(`AnonymizePosts`: --anon, 원본은 시각 시드 난수로 해시가 매번 달라 모양만 맞춤), `args`(`parse_query_args`, alias 펼침 포함), `precmd`(pre-command: eval·parse/expr·format·period·args/query·template; 견본 거래 `SAMPLE_XACT` 를 세션 장부에 읽어 첫 posting 을 문맥으로 씀, 트리 덤프는 `Op::dump`(주소는 이 프로세스 것), `Format::dump`, `times::show_period_tokens`·`DateInterval::dump`), `command`(balance/register/csv/print/accounts/payees 진입점과 출력) | report.cc/h, output.cc, chain.cc, filters.cc, compare.cc, iterators.cc, print.cc |
| `commands.rs` | 명령·pre-command 이름표(`lookup_command`·`lookup_precommand`)와 실행 진입점 `run_command`(→ `report::command::run`)/`run_precommand`(→ `report::precmd`, push/pop/source) | report.cc lookup COMMAND/PRECOMMAND |
| `sha1.rs` | SHA-1 hex(`convert` 의 중복 판정 키) | utils.h sha1sum |
| `cli/` | `mod`(main 흐름: 조기 argv 스캔 → `Session::initialize` → `--now` 선스캔 → 옵션 → script/명령/REPL, 종료 코드, `execute_command_wrapper(at_repl)` 의 줄마다 push/pop), `repl`(`split_arguments`, `--script` 줄 실행(첫 실패에서 멈춤), REPL(배너 → 장부 → stdin 줄, 프롬프트 없음, `quit` 접두)), `msg`(옵션·초기화·명령 오류 문구, 버전 배너) | main.cc, global.cc |

`amount_tests.rs` 는 numbers fixture 값을 라이브러리로 재현하는 단위 테스트다(rounding-ties 전부 포함).

## 핵심 설계

- 금액 = `Rational` + `prec`(입력·계산 자릿수) + `keep`(표시를 commodity 자릿수 대신 `prec` 로) + `cost_prec` + `Option<Commodity>`. `None` 은 null commodity 다. null commodity 자체(`pool::null_commodity()`)는 bare `D` 스타일을 들고 있어서 출력 때만 쓴다.
- `Commodity` 는 `Rc` 핸들이다. 기본 commodity 와 그 lot 변형은 `Base`(기호·자릿수·플래그·smaller/larger, `Cell`/`RefCell`)를 공유한다. `==` 는 pool 항목 동일성이다. lot 은 `pool::find_or_create_annotated` 로 한 번만 만들어진다. `id()` 는 생성 순번이고 `Balance` 키로 쓴다.
- 전역 상태는 스레드 로컬이다. 단위 테스트는 스레드마다 `pool::reset()` 로 시작한다. pool 은 `RefCell` 이라 pool 함수 안에서 금액 연산을 부르지 않는다(null commodity·`keep_base` 는 따로 둬서 언제든 읽을 수 있다).
- 오류는 `AmountError { msg }` 하나다. `msg` 는 원본이 `Error: ` 뒤에 찍는 문구 그대로다. 맥락 줄(파일·줄·posting 인용)은 호출 쪽(01)이 붙인다.
- 시각 인자는 `Option<DateTime>` 이고 `None` 이면 `--now`(없으면 실제 현재 시각)다.
- 식 엔진이 필요한 곳(`commodity … value`, `((expr))` lot, 괄호 `P` 가격)은 `pool::set_value_expr_hook` 으로 꽂는다. 아직 훅이 없으면 가격 없음으로 본다.

## 이어받을 때

- (02 에서 반영됨) `--now` → `datetime::set_epoch`, `--time-colon` → `commodity::set_time_colon_by_default`(또는 h/m 에 `STYLE_TIME_COLON`), `--decimal-comma` → `commodity::set_decimal_comma_by_default`, `--base` → `pool::set_keep_base`, `--decimal-places N` → `pool::commodities()` 를 돌며 큰 자릿수만 N 으로 낮추고 `STYLE_NO_MIGRATE`.
- 04/10: 표시는 `Amount::print(PRINT_*)`. 값이 표시상 0 이면 value 층이 commodity 없이 `0` 을 찍는다(`is_zero`). 정렬은 `balance::compare_by_commodity`. `-V`/`-X` 는 `Amount::value`/`Balance::value`, `-X A,B` 목록 처리는 value 층(원본 value.cc `exchange_commodities`).

## 장부 모델(01)

- 객체는 `Journal` 의 arena 에 넣고 인덱스(`PostId`·`XactId`·`AccountId`)로 서로 가리킨다. 거래·posting 은 파싱을 시작할 때 arena 에 넣고, 받아들인 것만 `xact_list`·`Account::posts` 에 오른다. 실패한 거래는 arena 에 고아로 남는다.
- 자동·주기 거래도 `Xact` 이고 `XactKind::Auto/Period` 로 구분한다. 템플릿 posting 은 `xact: None`.
- 식 평가는 `expr::Env::new(&journal)` 에 `push_obj(ObjRef::Post(id))` 처럼 객체를 쌓아서 한다. 이름 해석은 안쪽 프레임 → `define` 전역 → `builtins::lookup_global` 순이다. 새 식 함수는 `builtins.rs` 의 이름표와 `call_obj`/`call_global` 에 더한다.
- 오류: 함수는 `crate::error::Result` 를 돌려주고, 맥락 줄은 원본처럼 오류가 위로 올라가며 `add_error_context` 로 쌓인다. 파서 루프가 줄 단위로 잡아 `While parsing file ...` 와 함께 찍는다.
- 경고 위치는 `Journal::current`(읽는 중인 파일·줄). 읽기가 끝나면 `None` 이다.
- 경로는 `$PWD` 가 같은 폴더를 가리키면 그 표기를 쓴다(맥의 `/private/tmp`). fixture 러너가 `PWD` 를 넘긴다.

## 이어받을 때(01 이후)

- 장부 안 `--opt` 줄은 `ReadSettings::option_hook` 으로 넘어온다(false 면 `Illegal option --x`). 이 훅은 `Session::read_file` 이 건다.
- 04/10: 식 출력은 `Expr::print`·`Op::to_text`, 질의는 `query::Query`. 계정 합계는 `builtins::account_total`(보고용 xdata 없음, 확정 posting 합).
- 12/20: 주기 거래는 `journal.period_xacts`, 기간은 `PeriodData::period`(`DateInterval`). `stabilize`·`find_period`·다음 구간 계산은 아직 없다(원본 times.cc 1783-2100).
- 13: print 에 필요한 원문 정보는 `Post::amount_expr`·`assigned_amount`·`given_cost`·`Item::note`·`Metadata::from_note`·`POST_CALCULATED` 등으로 남아 있다.

## 옵션과 세션(02)

- 옵션 값은 `sess.opts` 에서 긴 이름으로 읽는다: `handled("flat")`, `value("date-format")`(원값, 없으면 빈 문자열), `str("x")`(비면 `No argument provided for --x` 오류, 원본 `HANDLER(x).str()`), `expr("amount")`(`--amount`·`--total`·`--display-*` 의 `MergedExpr`, 식 문자열은 `text()`). 없는 이름은 panic 이다.
- 옵션을 켤 때는 `sess.option_on("limit", Some("?normalize"), Some("..."))`(값 있는 옵션) / `option_on("base", whence, None)`(플래그). 원본처럼 핸들러 본문 → 값 저장(핸들러가 값을 안 바꿨을 때만) → handled 순서다. 값만 바꾸는 `HANDLER(x).value = ...` 는 `opts.set_value`, `off()` 는 `opts.off`.
- 기본값: 형식 옵션들(`balance-format`, `register-format`, …)과 `abbrev-len` 은 처음부터 handled 다(원본 CTOR 의 `on(none, ...)`). `price-exp` 는 값 `24` 지만 handled 아님.
- 조회 순서: 명령줄 `CLI_SCOPES`(session → report → global), 장부·init 의 `--opt` 줄과 REPL 줄은 `JOURNAL_SCOPES`(global 없음), 환경 변수는 global 한 번 + session/report 한 번.
- report 상태(`sess.report`): `terminus`(`--now`/`--end`), `origin`, `gain_from`, `budget_flags`(`BUDGET_*`). REPL·script 의 줄마다 push/pop 은 `opts.clone()` + `report.clone()` 을 저장했다가 `opts.restore_scope(&saved, Scope::Report)` 로 되돌린다(전역 상태를 바꾸는 옵션은 원본처럼 남는다).
- 오류: 일반 오류는 `Failure::Error` → `cli::report_error`(맥락 줄 + `Error: `) → 1, 파싱 오류는 `Failure::Count(n)` → 종료 코드 n. 초기화(env·init) 단계의 일반 오류는 맥락 없이 `Exception during initialization: `.
- `--date-format`·`--datetime-format` 은 `normalize_options` 가 `datetime::set_date_format` 으로 넘기고, 원본처럼 written(`Date::written`)과 printed(`datetime::printed_date`) 둘 다 바뀐다.

## 이어받을 때(02 이후)

- (04 에서 일부 반영) `--output FILE` 과 pager 는 `report::command::write_output` 이 쓴다(pager 는 원본처럼 공백으로 나눠 셸 없이 실행, 실패하면 `Warning: pager process exited abnormally`). `--options` 는 `options::report_options`(원본 세 scope 의 출력 순서 표)가 만든 글을 `Session::output_prefix` 에 두고 `write_output` 이 명령 출력 앞에 붙인다(출력이 없는 명령도 `cli::finish_output` 이 찍음). 열 폭은 `normalize_options` 가 `date-width`·`payee-width`… 값으로 채운다.
- 10: `limit`·`only`·`display`·`period`·`sort`… 는 원본 핸들러대로 합쳐진 문자열이다. `--bold-if`·`--group-by`·`--revalued-total` 은 문자열만 저장한다(원본은 옵션 처리 때 식을 파싱해서 문법 오류가 그때 난다).
- 명령 구현은 `commands::run_command`(장부 읽기·`normalize_options` 뒤)와 `run_precommand` 에 이름별로 더한다.
- (30 에서 반영됨) report 스택은 `Session::report_stack`(현재 report 아래쪽 사본들). `push_report`/`pop_report` 는 report 범위 옵션과 `ReportState` 만 되돌린다. 빈 스택 `pop` 은 원본 assert 문구(`msg::POP_EMPTY_STACK`).
- 15: price db 경로·`Transactions not allowed in price history file` 은 `read_journal_files` 에 있다. `--download`·`--getquote` 는 값만 있다. `--master-account` 는 `ReadSettings::master`(price db 는 제외), `--lot-matching` 은 `Journal::lot_matching`. `--day-break`·`--time-round` 는 `Journal::day_break`·`time_round`(read 때 옵션에서) 로 timelog 가 쓴다.

## 출력 엔진(04)

- 식 평가 scope: `Report::env(&journal)` 가 `Frame::Obj(ObjRef::Report)` 를 깔고, 그 위에 `push_obj(Post/Account/Xact)` 를 쌓는다(원본 `bind_scope_t(report, post)`). 이름 찾기는 안쪽 객체 → report 프레임(define → `lookup_global` 의 session 함수 → session 옵션 → report 함수 → report 옵션) 순이다. 옵션은 `option:<id>` 함수로 돌아오고, 인자 없는 옵션은 handled bool, `OPTION_INT`(폭 옵션)는 정수(빈 값 0), 나머지는 문자열이다.
- 함수 인자는 `eval::CallArgs` 로 게으르게 평가한다(`get`/`opt`/`has`). 원본이 인자를 꺼내는 순서대로 꺼내야 `While calling function 'f (…)':` 문맥이 같다(해결된 인자는 값, 아니면 `<#EXPR …>`). `justify` 는 GCC 의 오른쪽→왼쪽 평가 때문에 3,4,5 → 0 → 2 → 1 순이다.
- `Error::calc`(원본 calc_error)만 format 평가에서 `While calculating format expression:` 문맥을 얻는다. 새 오류가 calc_error 이면 `Error::calc` 로 만든다.
- `op_context` 는 relaxed 로 찍는다(`{3}` 가 아니라 `3`). `<#EXPR …>` 안은 relaxed 아님.
- 사슬(`report::chain`)의 display_filter 는 0 금액 거르기와 rounding 조정 `<Adjustment>`(원본 `output_rounding`, `bidir_link` 없이 계정에만 붙음)를 한다. 순서는 아래 10 절. 생성 posting(interval)은 `journal.xacts`/`posts` arena 에 `ITEM_GENERATED` 로 더한다(`xact_list` 에는 안 오름).
- 출력은 `String` 에 모았다가 명령 끝(오류 포함)에 stdout 또는 `--output` 파일로 쓴다.

## 이어받을 때(04 이후)

- (10 에서 반영됨) sort·sort_xacts, collapse/depth, subtotal, head/tail, related, alias 확장, accounts 정렬. 남은 필터는 아래 "이어받을 때(10 이후)".
- (11 에서 반영됨) balance 트리는 `FormatAccounts`(mark_accounts/post_account/flush). `-%` 는 `percent`(report 함수)와 `display_parent`(가장 가까운 표시되는 조상, 없으면 직속 부모; `report::scoped`)로 계산한다. `--empty` 면 `scrub` 이 계정 문맥에서 visited posting 의 통화마다 0 항목을 넣은 `Balance` 를 돌려준다(`-X`/`-V` 때는 안 함, `Balance::insert_zero_for`).
- (12 에서 반영됨) register 의 `<Adjustment>`·`<Revalued>`(-V/-X/-G/-B), `--empty` 빈 기간, `--dow`·`--by-payee`, transfer_details, `-A` 의 기간별 계정 평균(`CalcPosts::period_average`). 생성 posting 은 원본 `create_post` 처럼 늘 계정 posting 목록에 붙는다(그래서 `bal -M` 이 생성 posting 으로 합계를 낸다). report 의 `now`/`today`/`value_date` 는 `Report::terminus`(`--now`, `-e` 전날). `market(v, date, exchange)` 는 `Value::exchange_commodities`(`A,B`·`A:B`·`A!`·`A=P`)를 쓴다.
- 값 층 함정: 원본 value 뺄셈은 끝에 simplify(실제 0 → 정수 0, 한 통화 balance → amount)하고, 정수 − 통화 금액은 통화 없는 금액이 된다. balance 의 unreduce 는 덧셈으로 다시 만들어 0 항목이 빠진다.
- (13 에서 반영됨) `print` 는 `report::print` 에 원본 레이아웃대로 있고 `--raw` 도 된다.
- (15 에서 반영됨) prices·pricedb·pricemap. 합성 posting 의 `datetime` 은 `PostX::datetime`.
- (19 에서 반영됨) cleared 는 balance 출력기 + `amount` 에 `(amount, cleared ? amount : 0)` 추가. 계정 함수 `latest_cleared`·`earliest`·`latest` 는 그 계정 자기 posting 전체(필터 무관)에서 찾는다.
- (20 에서 반영됨) budget·`--budget`·`--add-budget`·`--unbudgeted`·`--forecast`. 바깥 사슬(`chain_pre_post_handlers(cx, base)`)이 limit → sort(date) → budget → limit 순. `Report::origin`·`budget_flags` 는 `ReportState` 에서 옮겨 온다.
- `--truncate` 는 `format::truncate::set_default_style`(스레드 전역, 원본 static)로 넘어간다.

## 질의와 필터 체인(10)

- 사슬 순서는 원본 그대로다. 바깥: limit. 안쪽(데이터가 지나는 순서): related → interval(`--period`) → subtotal → collapse/depth → sort/sort-xacts → calc → display_filter → only → display → head/tail → (forecast-while) → 출력. 계정 보고는 calc → only 만 탄다. `accounts`·`payees` 는 `posts_report_quick` 로 바깥 체인만 탄다.
- 새 필터는 `report::filters` 에 `PostHandler` 로 만들고 `chain::chain_post_handlers` 의 원본 위치에 끼운다. 생성 posting 은 `filters::handle_value`(가상 여부 추론, date/value_date, 금액 또는 compound), 생성 거래는 `new_xact`. `<Total>` 같은 임시 계정은 arena 에 `ACCOUNT_TEMP` 로 더하고 master 자식에 넣는다(원본 `temps.create_account`).
- `--sort` 는 `sort::SortOrder::new(text)`(파싱은 사슬을 만들 때, 그래서 식 오류가 출력 전에 난다) → `sort_posts`/`sort_accounts`. 비교는 libstdc++ `stable_sort` 를 옮긴 `sort::stable_sort` 로 해야 섞인 통화(balance 키는 늘 같음) 순서가 Linux 원본과 같다. 키는 첫 비교 때 한 번만 계산한다(`*_EXT_SORT_CALC`). 계정 정렬에서 자기 posting 없는 부모는 식의 `amount` 를 `total` 로 바꿔 계산한다.
- 계정 보고 순회: `--sort` 가 있으면 형제끼리 정렬하고 각 계정 뒤에 그 하위 트리(`--flat` 이면 전체를 한 번에 정렬), 없으면 이름순 DFS.
- period 식 lexer 는 원본처럼 peek 한 UNKNOWN 토큰을 버리고 소문자로 보고한다(`for jan only Coffee` → `'coffee'`).

## 이어받을 때(10 이후)

- `--unrealized` 는 `revalue::ChangedValuePosts` 의 계정 보고 경로: `uses_cost_baseline` 이면 posting 마다 `cost_baseline` 을 더해 두었다가 flush 때 terminus 값과의 차를, 아니면 posting 사이 재평가 차를 `Equity:Unrealized Gains/Losses`(생성 계정, 방문 표시)에 반대 부호로 넣는다. 계정 보고에서도 이때는 running total 을 계산한다. `--inject` 는 `transfer::InjectPosts`(원본처럼 생성 posting 이 원래 계정 목록에 남아 balance 에 더해짐).
- `--group-by` 는 `report::group::PostSplitter`(값 순서로 묶음, 묶음마다 새 안쪽 사슬, 누적이면 사슬 유지). 원본의 `clear()` 대신 사슬을 다시 만들므로 posts/print/목록 명령은 기본 handler 를 만드는 클로저를 넘긴다(`chain::posts_report_grouped`·`posts_report_quick_grouped`). 계정 보고는 공유 `FormatAccounts` 를 묶음 뒤(postflush)에 찍는다. 제목은 `Report::group_title` 에 두고 formatter 가 첫 줄을 쓸 때 `emit_group_title` 로 찍는다(print 는 flush 때 빈 줄만). `-X` 정렬 키 변환은 `sort::exchange_sort_values`.
- `--payee-rewrite`·`--account-rewrite` 는 `transfer::RewritePosts`(늘 사슬에 있고 규칙이 없으면 그대로 넘김). `-H` 의 `nail_down` 은 report 함수로, commodity 에 계산된 `value_expr` annotation 을 붙인다. 그 식(과 `((expr))` lot)은 `cli::run` 이 꽂는 `expr::valuation_price` 훅으로 평가한다.
- (14 에서 반영됨) 목록 네 명령은 `report::lists` + `command::run` 의 `Kind::Quick`. commodities 는 기호 문자열로 묶어(원본 `commodity_compare`) lot 이 기본 commodity 와 한 줄이 된다.
- 12: `-s` 는 `SubtotalPosts`, `-n`/`--depth` 는 `CollapsePosts` 로 동작한다(`--collapse-if-zero` 포함).
