상태: 닫힘
의존: 00

# 03 숫자·금액·commodity·가격

## 포팅 전 동작

원본 출력은 아래 fixture 기록이 정본이다(`rust/tests/fixtures/numbers/index.md` 에 fixture 마다 한 줄 설명).

금액 표현과 산술
- [big-amounts](../rust/tests/fixtures/numbers/big-amounts/), [eval-division](../rust/tests/fixtures/numbers/eval-division/), [eval-percent](../rust/tests/fixtures/numbers/eval-percent/)
- 근거: [src/amount.h:89](../src/amount.h#L89) (extend_by_digits = 6), [src/amount.cc:577-652](../src/amount.cc#L577) (덧셈·뺄셈 정밀도), [src/amount.cc:673-721](../src/amount.cc#L673) (곱셈, `%`), [src/amount.cc:738-798](../src/amount.cc#L738) (나눗셈, 0 나눗셈)

반올림
- [rounding-ties](../rust/tests/fixtures/numbers/rounding-ties/), [rounding-modes](../rust/tests/fixtures/numbers/rounding-modes/), [rounding-cost-display](../rust/tests/fixtures/numbers/rounding-cost-display/), [rounding-cost-register](../rust/tests/fixtures/numbers/rounding-cost-register/), [register-adjustment](../rust/tests/fixtures/numbers/register-adjustment/), [register-adjustment-no-rounding](../rust/tests/fixtures/numbers/register-adjustment-no-rounding/), [cost-precision-widen](../rust/tests/fixtures/numbers/cost-precision-widen/)
- 근거: [src/amount.cc:176-235](../src/amount.cc#L176) (mpfr 를 거친 표시 반올림과 뒤쪽 0), [src/amount.cc:895-994](../src/amount.cc#L895) (round·truncate), [src/amount.cc:1040-1079](../src/amount.cc#L1040) (roundto half-away), [src/amount.h:352-356](../src/amount.h#L352) (display_rounded), [src/amount.cc:833-839](../src/amount.cc#L833) (cost 정밀도), [src/filters.cc:776-869](../src/filters.cc#L776) (`<Adjustment>`)

commodity 정밀도·스타일·구두점·출력 모양
- [precision-backpropagation](../rust/tests/fixtures/numbers/precision-backpropagation/), [precision-from-price](../rust/tests/fixtures/numbers/precision-from-price/), [precision-format-fixed](../rust/tests/fixtures/numbers/precision-format-fixed/), [precision-default-directive](../rust/tests/fixtures/numbers/precision-default-directive/)
- [style-mixed-prefix-suffix](../rust/tests/fixtures/numbers/style-mixed-prefix-suffix/), [style-price-only-commodity](../rust/tests/fixtures/numbers/style-price-only-commodity/)
- [punctuation-ambiguity](../rust/tests/fixtures/numbers/punctuation-ambiguity/), [punctuation-errors](../rust/tests/fixtures/numbers/punctuation-errors/), [punctuation-errors-periods](../rust/tests/fixtures/numbers/punctuation-errors-periods/), [cost-negative](../rust/tests/fixtures/numbers/cost-negative/)
- [negative-prefix](../rust/tests/fixtures/numbers/negative-prefix/), [display-zero](../rust/tests/fixtures/numbers/display-zero/), [display-zero-total](../rust/tests/fixtures/numbers/display-zero-total/), [quoted-symbol](../rust/tests/fixtures/numbers/quoted-symbol/), [quoted-symbol-bal](../rust/tests/fixtures/numbers/quoted-symbol-bal/)
- 근거: [src/amount.cc:1518-1548](../src/amount.cc#L1518) (parse_quantity), [src/amount.cc:1583-1626](../src/amount.cc#L1583) (접미·띄어쓰기 판정), [src/amount.cc:1692-1798](../src/amount.cc#L1692) (구두점 판정과 오류 문구), [src/amount.cc:1800-1833](../src/amount.cc#L1800) (정밀도 학습, 플래그 OR), [src/amount.cc:1979-2033](../src/amount.cc#L1979) (출력: 부호 위치, 접두·접미), [src/commodity.cc:299-358](../src/commodity.cc#L299) / [:425-435](../src/commodity.cc#L425) (기호 문자와 따옴표), [src/textual_directives.cc:117-134](../src/textual_directives.cc#L117) (`D`), [src/textual_directives.cc:830-843](../src/textual_directives.cc#L830) (format), [src/report.cc:176-184](../src/report.cc#L176) (`--decimal-places`)

lot (annotation)
- [lot-options](../rust/tests/fixtures/numbers/lot-options/), [lot-options-prices](../rust/tests/fixtures/numbers/lot-options-prices/), [lot-options-dates](../rust/tests/fixtures/numbers/lot-options-dates/), [lot-options-actual](../rust/tests/fixtures/numbers/lot-options-actual/), [lot-per-unit-digits](../rust/tests/fixtures/numbers/lot-per-unit-digits/), [lot-fuzzy-match](../rust/tests/fixtures/numbers/lot-fuzzy-match/), [lots-bal](../rust/tests/fixtures/numbers/lots-bal/), [lots-print](../rust/tests/fixtures/numbers/lots-print/), [lots-register](../rust/tests/fixtures/numbers/lots-register/), [lots-fixated-value](../rust/tests/fixtures/numbers/lots-fixated-value/), [lots-basis](../rust/tests/fixtures/numbers/lots-basis/)
- 근거: [src/pool.cc:242-300](../src/pool.cc#L242) (근사 매칭), [src/pool.cc:385-495](../src/pool.cc#L385) (exchange, per-unit 정규화, 원가), [src/amount.cc:1876-1894](../src/amount.cc#L1876) (`{{}}` 정규화), [src/annotate.cc:34-97](../src/annotate.cc#L34) (정렬 순서), [src/annotate.cc:253-277](../src/annotate.cc#L253) (출력), [src/annotate.cc:349-451](../src/annotate.cc#L349) (fixated, strip)

가격과 환산
- [price-same-time](../rust/tests/fixtures/numbers/price-same-time/), [price-with-time](../rust/tests/fixtures/numbers/price-with-time/), [price-with-time-latest](../rust/tests/fixtures/numbers/price-with-time-latest/), [price-with-time-list](../rust/tests/fixtures/numbers/price-with-time-list/), [implicit-prices](../rust/tests/fixtures/numbers/implicit-prices/), [price-as-of-now](../rust/tests/fixtures/numbers/price-as-of-now/), [price-as-of-end](../rust/tests/fixtures/numbers/price-as-of-end/), [price-gain](../rust/tests/fixtures/numbers/price-gain/), [register-revalued](../rust/tests/fixtures/numbers/register-revalued/)
- [value-primary](../rust/tests/fixtures/numbers/value-primary/), [value-primary-one-hop](../rust/tests/fixtures/numbers/value-primary-one-hop/), [value-primary-target](../rust/tests/fixtures/numbers/value-primary-target/), [exchange-multihop](../rust/tests/fixtures/numbers/exchange-multihop/), [exchange-no-path](../rust/tests/fixtures/numbers/exchange-no-path/), [exchange-list](../rust/tests/fixtures/numbers/exchange-list/)
- 근거: [src/amount.cc:1221-1302](../src/amount.cc#L1221) (value: PRIMARY/NOMARKET), [src/commodity.cc:40-54](../src/commodity.cc#L40), [src/pool.cc:516-620](../src/pool.cc#L516) (P 파싱, 같은 시각 덮어쓰기), [src/history.cc:195-245](../src/history.cc#L195), [src/history.cc:410-584](../src/history.cc#L410) (이웃 탐색, 최단 경로), [src/report.cc:881-941](../src/report.cc#L881) (market, lot 가격 대체), [src/report.h:851-893](../src/report.h#L851) (평가 시점), [src/filters.cc:1139-1255](../src/filters.cc#L1139) (revalued)

단위 변환
- [conversion](../rust/tests/fixtures/numbers/conversion/), [conversion-print](../rust/tests/fixtures/numbers/conversion-print/), [conversion-exchange](../rust/tests/fixtures/numbers/conversion-exchange/), [time-units](../rust/tests/fixtures/numbers/time-units/), [time-colon](../rust/tests/fixtures/numbers/time-colon/)
- 근거: [src/amount.cc:1121-1193](../src/amount.cc#L1121) (reduce/unreduce), [src/amount.cc:1913-1949](../src/amount.cc#L1913) (`C` 정규화·순환 검사), [src/amount.cc:249-275](../src/amount.cc#L249) (time colon)

일반 사용
- [basic-register](../rust/tests/fixtures/numbers/basic-register/), [basic-print](../rust/tests/fixtures/numbers/basic-print/)

## 목표

금액을 pure Rust 임의 정밀도 유리수 + 표시 자릿수·keep 플래그로 구현하고, 원본과 같은 정밀도 산술, 세 가지 반올림(표시용 이진 half-even, roundto half-away, truncate), commodity 정밀도·스타일 학습, 구두점 해석과 오류 문구, 출력 모양, lot annotation 의 정체성·정렬·출력, 가격 DB 와 `-V`/`-X`/`-B`/`-G` 환산, `C` 단위 변환을 원본과 같게 만든다.

범위 밖: 리포트 열 배치·폭(04), 명령별 출력 틀(명령 티켓), 장부 줄 파싱 틀(01).

## 합격 기준

- 위 목록의 fixture 전부 통과. `eval` fixture 는 eval 명령 티켓, bal/reg/print/prices/pricedb fixture 는 04 와 해당 명령 티켓이 들어온 뒤 판정한다.
- 반올림 함수는 `rounding-ties` 의 값 전부와 같은 결과를 내는 단위 테스트를 둔다.
- `scripts/check.sh` 통과(no-c-linkage: GMP/MPFR 연결 없음).

## 참조 SoT

- [sot/decisions/exact-rational-amounts.md](../sot/decisions/exact-rational-amounts.md)
- [sot/rules/display-rounding-binary-half-even.md](../sot/rules/display-rounding-binary-half-even.md)
- [sot/rules/three-rounding-modes.md](../sot/rules/three-rounding-modes.md)
- [sot/rules/commodity-precision-learned.md](../sot/rules/commodity-precision-learned.md)
- [sot/rules/commodity-style-flags-accumulate.md](../sot/rules/commodity-style-flags-accumulate.md)
- [sot/rules/number-punctuation-context.md](../sot/rules/number-punctuation-context.md)
- [sot/rules/amount-output-shape.md](../sot/rules/amount-output-shape.md)
- [sot/rules/lot-identity.md](../sot/rules/lot-identity.md)
- [sot/rules/price-lookup-timing.md](../sot/rules/price-lookup-timing.md)
- [sot/rules/valuation-v-vs-x.md](../sot/rules/valuation-v-vs-x.md)
- [sot/rules/balance-check-display-precision.md](../sot/rules/balance-check-display-precision.md)
- [sot/rules/rust-cargo-project.md](../sot/rules/rust-cargo-project.md)
- 용어: [commodity](../sot/terms/commodity.md), [cost-basis](../sot/terms/cost-basis.md), [price-database](../sot/terms/price-database.md), [value-expression](../sot/terms/value-expression.md)

## 메모
- CLI 가 아직 없어(01·02·04·명령 티켓) numbers fixture 는 하네스에서 0/58. 라이브러리 수준 판정은 `rust/src/amount_tests.rs` 단위 테스트로 대신했다: rounding-ties 38개 값 전부, rounding-modes, eval-division, eval-percent, display-zero(`is_zero`), big-amounts, punctuation-errors(-periods)·punctuation-ambiguity, style-mixed-prefix-suffix, precision-format-fixed(format 고정)·precision-default-directive·precision-from-price, time-units·time-colon, conversion, lot-per-unit-digits, lot-fuzzy-match, lot-options-actual 의 strip, exchange-multihop, value-primary-one-hop, price-same-time. 나머지(bal/reg/print/prices/pricedb 모양, `<Adjustment>`, revalued, `-B`/`-G`)는 04·10·명령 티켓이 이 API 위에서 판정한다.
- eval fixture 의 `$` 자릿수는 장부가 아니라 식 안 금액에서 온다(pre-command 는 장부를 안 읽음). 그래서 eval-percent 는 `$190`, display-zero 는 `$1/3` 이 자릿수 0 에서 0 이 된다.
- 질문: `--download`(getquote 스크립트)와 가격 조회 캐시는 옮기지 않았다. 임시 선택: 다운로드 없음(외부 스크립트 실행은 범위 판단 필요), 캐시는 결과가 같아 생략.
- 질문: 괄호 가격식 `P … (expr)`, `commodity … value`, lot `((expr))` 는 식 엔진이 필요하다. 임시 선택: `pool::set_value_expr_hook` 자리만 두고 훅이 없으면 가격 없음. 괄호 `P` 는 지금은 금액 파싱 오류가 난다(식 엔진 티켓에서 연결).
- 질문: 시각은 UTC 로만 다룬다(fixture 는 TZ=UTC). 다른 TZ 의 `P` 시각·`--now` 해석은 01·02 에서 정한다.
