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
| `unistring.rs` | 화면 폭 근사(`char_width`), ANSI 제거, `justify` | unistring.h |
| `value.rs` | `Value`(Null/Bool/Date/DateTime/Integer/Amount/Balance/String/Mask/Sequence/Scope/Expr): 산술·비교·`to_boolean`·`to_string`·`dump`(식 출력용 `{금액}`)·`print`(열 맞춤) | value.cc 핵심 |
| `expr/` | 값 식: `token`(lexer), `parser`(우선순위 하강), `op`(노드·`print`·`op_context`), `eval`(`Env` 스코프 체인·`calc`·lambda·`define`), `builtins`(post/xact/account/전역 함수 이름표), `Expr`(원문+트리, 첫 `calc` 에 compile) | token.cc, parser.cc, op.cc, expr.cc |
| `query.rs` | 보고 질의 → 식 트리(`Query::new(args, multiple_args).parse(subexpr)`), `sections`(show/only/bold/for) | query.cc |
| `journal/` | `Journal`(arena: `accounts`·`posts`·`xacts`, 목록 `xact_list`·`auto_xacts`·`period_xacts`), `item`(상태·날짜·메모·태그 `Metadata`·`Position`), `account`, `post`(플래그·날짜 규칙), `xact`(`XactKind::Plain/Auto/Period`, `item_context`, `magnitude`), `finalize`(null 추론·2통화 가격·fixated·exchange·균형·`verify`), `auto`(`add_xact`·`extend_xact`·자동 거래 적용·태그 검사·`parse_item_tags`) | journal.cc, xact.cc, item.cc, post.cc, account.cc, metadata.cc |
| `textual/` | 장부 파서: `mod`(줄 읽기·BOM/공백·줄 첫 글자 분기·오류 출력과 개수·`read_journal_file`), `directives`(account/commodity/payee/tag/apply/end/include/assert/check/eval/option/legacy A·C·D·N·P·Y), `xacts`(거래 머리줄·posting·cost·assertion/assignment·자동/주기 거래) | textual*.cc |
| `cli.rs` | 임시 진입점: `-f`·`--now`·`--strict`·`--pedantic`·`--permissive`·`--input-date-format`·`-p` 만 해석하고 장부를 읽는다(02 가 교체) | main.cc 일부 |

`amount_tests.rs` 는 numbers fixture 값을 라이브러리로 재현하는 단위 테스트다(rounding-ties 전부 포함).

## 핵심 설계

- 금액 = `Rational` + `prec`(입력·계산 자릿수) + `keep`(표시를 commodity 자릿수 대신 `prec` 로) + `cost_prec` + `Option<Commodity>`. `None` 은 null commodity 다. null commodity 자체(`pool::null_commodity()`)는 bare `D` 스타일을 들고 있어서 출력 때만 쓴다.
- `Commodity` 는 `Rc` 핸들이다. 기본 commodity 와 그 lot 변형은 `Base`(기호·자릿수·플래그·smaller/larger, `Cell`/`RefCell`)를 공유한다. `==` 는 pool 항목 동일성이다. lot 은 `pool::find_or_create_annotated` 로 한 번만 만들어진다. `id()` 는 생성 순번이고 `Balance` 키로 쓴다.
- 전역 상태는 스레드 로컬이다. 단위 테스트는 스레드마다 `pool::reset()` 로 시작한다. pool 은 `RefCell` 이라 pool 함수 안에서 금액 연산을 부르지 않는다(null commodity·`keep_base` 는 따로 둬서 언제든 읽을 수 있다).
- 오류는 `AmountError { msg }` 하나다. `msg` 는 원본이 `Error: ` 뒤에 찍는 문구 그대로다. 맥락 줄(파일·줄·posting 인용)은 호출 쪽(01)이 붙인다.
- 시각 인자는 `Option<DateTime>` 이고 `None` 이면 `--now`(없으면 실제 현재 시각)다.
- 식 엔진이 필요한 곳(`commodity … value`, `((expr))` lot, 괄호 `P` 가격)은 `pool::set_value_expr_hook` 으로 꽂는다. 아직 훅이 없으면 가격 없음으로 본다.

## 이어받을 때

- 02: `--now` → `datetime::set_epoch`, `--time-colon` → `commodity::set_time_colon_by_default`(또는 h/m 에 `STYLE_TIME_COLON`), `--decimal-comma` → `commodity::set_decimal_comma_by_default`, `--base` → `pool::set_keep_base`, `--decimal-places N` → `pool::commodities()` 를 돌며 큰 자릿수만 N 으로 낮추고 `STYLE_NO_MIGRATE`.
- 04/10: 표시는 `Amount::print(PRINT_*)`. 값이 표시상 0 이면 value 층이 commodity 없이 `0` 을 찍는다(`is_zero`). 정렬은 `balance::compare_by_commodity`. `-V`/`-X` 는 `Amount::value`/`Balance::value`, `-X A,B` 목록 처리는 value 층(원본 value.cc `exchange_commodities`).

## 장부 모델(01)

- 객체는 `Journal` 의 arena 에 넣고 인덱스(`PostId`·`XactId`·`AccountId`)로 서로 가리킨다. 거래·posting 은 파싱을 시작할 때 arena 에 넣고, 받아들인 것만 `xact_list`·`Account::posts` 에 오른다. 실패한 거래는 arena 에 고아로 남는다.
- 자동·주기 거래도 `Xact` 이고 `XactKind::Auto/Period` 로 구분한다. 템플릿 posting 은 `xact: None`.
- 식 평가는 `expr::Env::new(&journal)` 에 `push_obj(ObjRef::Post(id))` 처럼 객체를 쌓아서 한다. 이름 해석은 안쪽 프레임 → `define` 전역 → `builtins::lookup_global` 순이다. 새 식 함수는 `builtins.rs` 의 이름표와 `call_obj`/`call_global` 에 더한다.
- 오류: 함수는 `crate::error::Result` 를 돌려주고, 맥락 줄은 원본처럼 오류가 위로 올라가며 `add_error_context` 로 쌓인다. 파서 루프가 줄 단위로 잡아 `While parsing file ...` 와 함께 찍는다.
- 경고 위치는 `Journal::current`(읽는 중인 파일·줄). 읽기가 끝나면 `None` 이다.
- 경로는 `$PWD` 가 같은 폴더를 가리키면 그 표기를 쓴다(맥의 `/private/tmp`). fixture 러너가 `PWD` 를 넘긴다.

## 이어받을 때(01 이후)

- 02: `cli.rs` 를 옵션 표로 바꾼다. 장부 안 `--opt` 줄은 `ReadSettings::option_hook` 으로 넘어온다(false 면 `Illegal option --x`). 파일을 차례로 읽다 오류가 난 파일에서 멈추고 오류 개수로 끝나는 흐름은 `cli::read_journal` 에 있다.
- 04/10: 식 출력은 `Expr::print`·`Op::to_text`, 질의는 `query::Query`. 계정 합계는 `builtins::account_total`(보고용 xdata 없음, 확정 posting 합).
- 12/20: 주기 거래는 `journal.period_xacts`, 기간은 `PeriodData::period`(`DateInterval`). `stabilize`·`find_period`·다음 구간 계산은 아직 없다(원본 times.cc 1783-2100).
- 13: print 에 필요한 원문 정보는 `Post::amount_expr`·`assigned_amount`·`given_cost`·`Item::note`·`Metadata::from_note`·`POST_CALCULATED` 등으로 남아 있다.
