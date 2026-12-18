# rust/ 구조

std 만 쓴다(외부 crate·C 연결 금지). 동작의 정답은 `tests/fixtures/` 기록이다.

## 모듈 지도

| 모듈 | 책임 | 원본 |
|---|---|---|
| `bigint.rs` | 부호 있는 임의 정밀도 정수(u32 limb, Knuth 나눗셈, gcd, 10의 거듭제곱, 비트 이동) | GMP mpz |
| `rational.rs` | 기약 분수 `Rational`. `roundto`(10진 half-away), `truncate`, `floor`/`ceil`, `to_fixed`(표시용 이진 근사 → half-even) | GMP mpq, MPFR 출력 |
| `cursor.rs` | 바이트 커서(peek/get/unget, `peek_next_nonws`, `READ_INTO` 의 `read_into`) | istream 파싱 습관 |
| `datetime.rs` | `Date`(1970 기준 일수), `DateTime`(초), `--now` 값(`set_epoch`/`current_time`), 임시 날짜 파서 | times.cc 일부 |
| `commodity.rs` | `Commodity` 핸들, 스타일·상태 플래그 상수, 기호 파싱·따옴표 규칙, 전역 `decimal_comma_by_default`·`time_colon_by_default` | commodity.cc |
| `annotate.rs` | lot `Annotation`(price/date/tag/value_expr + 플래그), 파싱·출력, `KeepDetails`, `Commodity::strip_annotations` | annotate.cc |
| `amount.rs` | `Amount`: 정밀도 산술(+−×÷, `%`), 반올림 세 종류, `is_zero`, reduce/unreduce, `value()`(-V/-X), annotate/strip | amount.cc |
| `amount_parse.rs` | `Amount::parse`(구두점 판정·오류 문구·정밀도/스타일 학습), `parse_conversion`, `C`/`D`/`format` 지시어 도우미 | amount.cc, textual_directives.cc |
| `amount_print.rs` | `format_quantity`(자릿수·뒤쪽 0·천단위·소수점 쉼표·time colon), `Amount::print(flags)` | amount.cc 출력부 |
| `pool.rs` | 스레드 로컬 commodity pool: 생성·조회·alias, lot 인터닝과 근사 매칭, `exchange`(@/@@ → lot), `P` 줄 파싱, `-X A=…` 가격식 | pool.cc |
| `history.rs` | 가격 그래프(`History`), `PricePoint`, `Commodity::find_price`(이웃 한 단계 / 4-ary heap Dijkstra), `map_prices` | history.cc |
| `balance.rs` | `Balance`(commodity 별 합), `compare_by_commodity` 표시 순서, value/strip/곱·나눗셈 | balance.cc 핵심 |

`amount_tests.rs` 는 numbers fixture 값을 라이브러리로 재현하는 단위 테스트다(rounding-ties 전부 포함).

## 핵심 설계

- 금액 = `Rational` + `prec`(입력·계산 자릿수) + `keep`(표시를 commodity 자릿수 대신 `prec` 로) + `cost_prec` + `Option<Commodity>`. `None` 은 null commodity 다. null commodity 자체(`pool::null_commodity()`)는 bare `D` 스타일을 들고 있어서 출력 때만 쓴다.
- `Commodity` 는 `Rc` 핸들이다. 기본 commodity 와 그 lot 변형은 `Base`(기호·자릿수·플래그·smaller/larger, `Cell`/`RefCell`)를 공유한다. `==` 는 pool 항목 동일성이다. lot 은 `pool::find_or_create_annotated` 로 한 번만 만들어진다. `id()` 는 생성 순번이고 `Balance` 키로 쓴다.
- 전역 상태는 스레드 로컬이다. 단위 테스트는 스레드마다 `pool::reset()` 로 시작한다. pool 은 `RefCell` 이라 pool 함수 안에서 금액 연산을 부르지 않는다(null commodity·`keep_base` 는 따로 둬서 언제든 읽을 수 있다).
- 오류는 `AmountError { msg }` 하나다. `msg` 는 원본이 `Error: ` 뒤에 찍는 문구 그대로다. 맥락 줄(파일·줄·posting 인용)은 호출 쪽(01)이 붙인다.
- 시각 인자는 `Option<DateTime>` 이고 `None` 이면 `--now`(없으면 실제 현재 시각)다.
- 식 엔진이 필요한 곳(`commodity … value`, `((expr))` lot, 괄호 `P` 가격)은 `pool::set_value_expr_hook` 으로 꽂는다. 아직 훅이 없으면 가격 없음으로 본다.

## 이어받을 때

- 01: posting 금액은 `Amount::parse(&mut cursor, flags)` 로 읽고 `cursor.pos` 로 이어 간다. cost 는 `PARSE_NO_MIGRATE`. `@`/`@@` 는 `pool::exchange`. `P` 는 `pool::parse_price_directive`, `C`/`D`/`format` 은 `amount_parse` 의 도우미. 균형 판정은 `is_zero()`(표시 자릿수), 가격 추정은 `is_realzero()`. `datetime::parse_date` 는 임시 구현이라 원본 형식 목록·오류 문구로 바꿔야 한다.
- 02: `--now` → `datetime::set_epoch`, `--time-colon` → `commodity::set_time_colon_by_default`(또는 h/m 에 `STYLE_TIME_COLON`), `--decimal-comma` → `commodity::set_decimal_comma_by_default`, `--base` → `pool::set_keep_base`, `--decimal-places N` → `pool::commodities()` 를 돌며 큰 자릿수만 N 으로 낮추고 `STYLE_NO_MIGRATE`.
- 04/10: 표시는 `Amount::print(PRINT_*)`. 값이 표시상 0 이면 value 층이 commodity 없이 `0` 을 찍는다(`is_zero`). 정렬은 `balance::compare_by_commodity`. `-V`/`-X` 는 `Amount::value`/`Balance::value`, `-X A,B` 목록 처리는 value 층(원본 value.cc `exchange_commodities`).
