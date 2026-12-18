상태: 닫힘
의존: 03

# 01 장부 읽기·파싱·오류 보고

## 포팅 전 동작

원본 출력은 아래 fixture 기록이 정본이다(`rust/tests/fixtures/journal/index.md` 에 fixture 마다 한 줄 설명).

오류 모으기와 종료 코드
- [multi-errors](../rust/tests/fixtures/journal/multi-errors/), [multi-errors-skip-rest](../rust/tests/fixtures/journal/multi-errors-skip-rest/), [exit-report-error](../rust/tests/fixtures/journal/exit-report-error/)
- 근거: [src/textual.cc:47-85](../src/textual.cc#L47) (줄마다 try/catch, 오류 개수 세기), [src/textual.cc:240-258](../src/textual.cc#L240) (error_flag 와 들여쓴 줄 건너뛰기), [src/textual.cc:391-392](../src/textual.cc#L391) (오류가 있으면 error_count), [src/main.cc:187-196](../src/main.cc#L187) (종료 코드 = 오류 개수)

오류 맥락 블록
- [error-contexts](../rust/tests/fixtures/journal/error-contexts/), [error-contexts-assertion](../rust/tests/fixtures/journal/error-contexts-assertion/), [error-contexts-periodic](../rust/tests/fixtures/journal/error-contexts-periodic/), [error-contexts-periodic-unbalanced](../rust/tests/fixtures/journal/error-contexts-periodic-unbalanced/), [error-contexts-include](../rust/tests/fixtures/journal/error-contexts-include/), [error-contexts-pedantic](../rust/tests/fixtures/journal/error-contexts-pedantic/), [strict-warnings](../rust/tests/fixtures/journal/strict-warnings/), [account-check](../rust/tests/fixtures/journal/account-check/)
- 근거: [src/error.cc:45-66](../src/error.cc#L45) (line_context), [src/item.cc:504-529](../src/item.cc#L504) (item_context), [src/xact.cc:928-933](../src/xact.cc#L928), [src/textual_xacts.cc:299-303](../src/textual_xacts.cc#L299), [src/textual_xacts.cc:898-902](../src/textual_xacts.cc#L898), [src/journal.cc:137-193](../src/journal.cc#L137) (strict/pedantic 검사)

줄 분류·지시어·머리줄
- [directive-errors](../rust/tests/fixtures/journal/directive-errors/), [directive-short-option](../rust/tests/fixtures/journal/directive-short-option/), [apply-mismatch](../rust/tests/fixtures/journal/apply-mismatch/), [leading-whitespace](../rust/tests/fixtures/journal/leading-whitespace/), [bom-crlf](../rust/tests/fixtures/journal/bom-crlf/), [comment-lines](../rust/tests/fixtures/journal/comment-lines/), [metadata-tags](../rust/tests/fixtures/journal/metadata-tags/), [payee-parse](../rust/tests/fixtures/journal/payee-parse/), [xact-state-print](../rust/tests/fixtures/journal/xact-state-print/), [xact-state-cleared](../rust/tests/fixtures/journal/xact-state-cleared/), [xact-state-uncleared](../rust/tests/fixtures/journal/xact-state-uncleared/)
- 근거: [src/textual.cc:234-348](../src/textual.cc#L234) (첫 글자로 줄 분류), [src/textual.cc:135-201](../src/textual.cc#L135) (BOM·줄 끝 공백 제거), [src/textual_directives.cc:993-1124](../src/textual_directives.cc#L993) (인자 검사가 분기보다 먼저), [src/textual_xacts.cc:950-1042](../src/textual_xacts.cc#L950) (머리줄), [src/textual_xacts.cc:479-499](../src/textual_xacts.cc#L479) (posting 상태 상속), [src/xact.cc:980-983](../src/xact.cc#L980) (금액이 모두 빈 거래 버림)

날짜와 연도 추론
- [date-formats](../rust/tests/fixtures/journal/date-formats/), [date-formats-invalid](../rust/tests/fixtures/journal/date-formats-invalid/), [date-formats-two-digit-year](../rust/tests/fixtures/journal/date-formats-two-digit-year/), [date-formats-bare-year](../rust/tests/fixtures/journal/date-formats-bare-year/), [date-formats-input-default](../rust/tests/fixtures/journal/date-formats-input-default/), [date-formats-input-option](../rust/tests/fixtures/journal/date-formats-input-option/)
- [year-inference](../rust/tests/fixtures/journal/year-inference/), [year-inference-now](../rust/tests/fixtures/journal/year-inference-now/), [year-inference-include](../rust/tests/fixtures/journal/year-inference-include/), [year-inference-apply](../rust/tests/fixtures/journal/year-inference-apply/), [year-inference-legacy](../rust/tests/fixtures/journal/year-inference-legacy/)
- 근거: [src/times.cc:2507-2512](../src/times.cc#L2507) (형식 목록 순서), [src/times.cc:197-296](../src/times.cc#L197) (구분자 정규화·왕복 검증·연도 추론), [src/textual_directives.cc:511-566](../src/textual_directives.cc#L511) (year / apply year), [src/textual_directives.cc:388-414](../src/textual_directives.cc#L388) (include 전후 저장·복원)

거래 균형
- [virtual-balance](../rust/tests/fixtures/journal/virtual-balance/), [virtual-balance-unbalanced](../rust/tests/fixtures/journal/virtual-balance-unbalanced/), [virtual-balance-two-null](../rust/tests/fixtures/journal/virtual-balance-two-null/), [virtual-balance-misspelled](../rust/tests/fixtures/journal/virtual-balance-misspelled/)
- [balance-precision](../rust/tests/fixtures/journal/balance-precision/), [balance-precision-undeclared](../rust/tests/fixtures/journal/balance-precision-undeclared/), [balance-precision-visible-diff](../rust/tests/fixtures/journal/balance-precision-visible-diff/)
- 근거: [src/xact.cc:281-317](../src/xact.cc#L281) (real·`[ ]` 그룹, 빈 금액 규칙), [src/xact.cc:129-135](../src/xact.cc#L129) (misspelled 판정), [src/xact.cc:847-866](../src/xact.cc#L847) / [:925-948](../src/xact.cc#L925) (표시 정밀도로 0 판정), [src/textual_directives.cc:824-845](../src/textual_directives.cc#L824) (format 이 정밀도 고정)

잔액 assertion
- [assertion-cases](../rust/tests/fixtures/journal/assertion-cases/), [assertion-cases-same-xact](../rust/tests/fixtures/journal/assertion-cases-same-xact/), [assertion-cases-permissive](../rust/tests/fixtures/journal/assertion-cases-permissive/), [assertion-cases-assign-print](../rust/tests/fixtures/journal/assertion-cases-assign-print/)
- 근거: [src/textual_xacts.cc:358-448](../src/textual_xacts.cc#L358) (날짜 cutoff 누계), [src/textual_xacts.cc:711-863](../src/textual_xacts.cc#L711)

자동 거래·주기 거래
- [auto-xact-order](../rust/tests/fixtures/journal/auto-xact-order/), [auto-xact-order-print](../rust/tests/fixtures/journal/auto-xact-order-print/), [auto-xact-order-generated](../rust/tests/fixtures/journal/auto-xact-order-generated/), [auto-xact-state](../rust/tests/fixtures/journal/auto-xact-state/), [auto-xact-state-print](../rust/tests/fixtures/journal/auto-xact-state-print/), [auto-xact-amounts](../rust/tests/fixtures/journal/auto-xact-amounts/), [auto-xact-amounts-account](../rust/tests/fixtures/journal/auto-xact-amounts-account/), [auto-xact-amounts-assert](../rust/tests/fixtures/journal/auto-xact-amounts-assert/), [auto-xact-amounts-assert-directive](../rust/tests/fixtures/journal/auto-xact-amounts-assert-directive/), [auto-xact-named](../rust/tests/fixtures/journal/auto-xact-named/), [auto-xact-divider](../rust/tests/fixtures/journal/auto-xact-divider/)
- [period-forecast-monthly](../rust/tests/fixtures/journal/period-forecast-monthly/), [period-forecast-weekly](../rust/tests/fixtures/journal/period-forecast-weekly/)
- 근거: [src/journal.cc:541-555](../src/journal.cc#L541) / [:620-649](../src/journal.cc#L620) (add_xact 때 적용), [src/xact.cc:1394-1659](../src/xact.cc#L1394) (배수·고정 금액, 상태 상속, verify), [src/textual_xacts.cc:59-187](../src/textual_xacts.cc#L59) (`=` 줄 문법), [src/textual_xacts.cc:264-306](../src/textual_xacts.cc#L264) (주기 거래 등록 시 균형)

일반 사용
- [basic-register](../rust/tests/fixtures/journal/basic-register/), [basic-balance](../rust/tests/fixtures/journal/basic-balance/)

## 목표

장부 파일(include 포함)을 읽어 거래·자동 거래·주기 거래·지시어를 원본과 같은 순서와 시점으로 journal 에 넣는다. 오류는 줄 단위로 잡아 계속 파싱하고, 오류 맥락 블록을 원본과 같은 순서·모양으로 stderr 에 찍고, 오류가 하나라도 있으면 리포트를 내지 않고 오류 개수로 끝난다. 날짜는 원본 형식 목록과 연도 추론 규칙을 따르고, 날짜 라이브러리 오류 문구도 원본 문구를 그대로 낸다.

범위 밖: `python` 지시어 실행(오류 처리만 [out-of-scope](../sot/rules/out-of-scope.md) 대로), forecast·budget 리포트 계산 자체(리포트 티켓). 금액 파싱·표시 규칙은 03.

## 합격 기준

- stdout 이 빈 오류 fixture(종료 코드가 0 이 아닌 것과 strict-warnings·account-check·auto-xact-named 의 stderr)는 이 티켓만으로 통과한다.
- 나머지 fixture(bal/reg/print 출력이 있는 것)는 04 와 balance·register·print 명령 티켓이 들어온 뒤 위 목록 전부 통과한다.
- `scripts/check.sh` 통과.

## 참조 SoT

- [sot/rules/parse-errors-collected.md](../sot/rules/parse-errors-collected.md)
- [sot/rules/exit-code-error-count.md](../sot/rules/exit-code-error-count.md)
- [sot/rules/error-output-layout.md](../sot/rules/error-output-layout.md)
- [sot/rules/date-parsing-formats.md](../sot/rules/date-parsing-formats.md)
- [sot/rules/yearless-date-inference.md](../sot/rules/yearless-date-inference.md)
- [sot/rules/balance-groups-virtual.md](../sot/rules/balance-groups-virtual.md)
- [sot/rules/balance-check-display-precision.md](../sot/rules/balance-check-display-precision.md)
- [sot/rules/balance-assertion-date-order.md](../sot/rules/balance-assertion-date-order.md)
- [sot/rules/auto-xact-applies-after-definition.md](../sot/rules/auto-xact-applies-after-definition.md)
- [sot/rules/auto-xact-amount-multiplier.md](../sot/rules/auto-xact-amount-multiplier.md)
- [sot/rules/out-of-scope.md](../sot/rules/out-of-scope.md)
- [sot/decisions/fixture-path.md](../sot/decisions/fixture-path.md)
- [sot/decisions/runtime-over-manual.md](../sot/decisions/runtime-over-manual.md)
- 용어: [journal-file](../sot/terms/journal-file.md), [transaction](../sot/terms/transaction.md), [posting](../sot/terms/posting.md), [virtual-posting](../sot/terms/virtual-posting.md), [automated-transaction](../sot/terms/automated-transaction.md), [periodic-transaction](../sot/terms/periodic-transaction.md), [transaction-state](../sot/terms/transaction-state.md), [transaction-metadata](../sot/terms/transaction-metadata.md)

## 메모

- 통과(이 티켓만으로): journal 25/59. stdout 이 빈 오류 fixture 전부와 strict-warnings·account-check·auto-xact-named 의 stderr·exit_code 는 맞는다(이 셋은 bal 출력 때문에 fixture 전체로는 아직 실패).
- 남은 34개는 모두 stdout(bal/reg/print) 차이뿐이고 stderr·exit_code 는 맞는다. 04·11(bal)·12(reg)·13(print)·20(forecast) 이 들어온 뒤 판정한다. 파싱 결과는 `rust/src/textual/tests.rs` 단위 테스트(연도 추론, include 격리, 자동 거래 배수·`$account`·상태 상속, assignment, 상태·코드, 태그)로 확인했다.
- 임시 CLI(`rust/src/cli.rs`)는 `-f`·`--now`·`--strict`·`--pedantic`·`--permissive`·`--input-date-format`·`-p` 만 안다. 모르는 옵션은 조용히 무시한다. 02 가 교체한다.
- 아직 없는 것(해당 티켓 몫): 시간 기록 `i`/`o` 지시어(길이·날짜 검사만), lot 매칭 정책(finalize phase 5), 거래 hash, `--effective` 계열, 기간 `stabilize`/반복, 식 함수는 자주 쓰는 일부만(`expr/builtins.rs`), 화면 폭은 근사.
- 질문: 03 단위 테스트 `price_same_time_later_wins` 가 `P 2024-01-01 10:00 AAPL $100`(초 없음)을 썼는데, 원본 `parse_datetime` 은 `%Y/%m/%d %H:%M:%S` 와 `%m/%d/%Y %H:%M:%S` 만 시도하므로 초가 없으면 `Invalid date/time` 이다. 임시 선택: 원본 소스대로 하고 테스트 입력을 `10:00:00` 으로 바꿨다. fixture(price-with-time*)는 모두 초가 있다.
- 질문: macOS 에서는 `/tmp` 가 `/private/tmp` 로 풀려 오류 경로가 달라진다. 임시 선택: `$PWD` 가 같은 폴더면 그 표기를 쓰고, fixture 러너가 `PWD=/tmp/abacus-fx` 를 넘긴다. Linux 채점에는 영향이 없다.
