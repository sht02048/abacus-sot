상태: 열림
의존: 01, 02, 03, 10, 13

## 포팅 전 동작

`equity` 는 마지막 posting 날짜, payee `Opening Balances` 의 거래 하나로 계정·통화별 잔액을 찍고, 끝에 합계의 반대 금액을 `Equity:Opening Balances` 줄로 통화별로 붙인다(0 통화 제외). 출력은 print 레이아웃이다.

- fixture: [equity](../rust/tests/fixtures/reports/equity/)
- fixture: [equity-filter](../rust/tests/fixtures/reports/equity-filter/)

원본 근거:
- src/report.cc:2255-2257 equity → print_xacts + generated
- src/filters.cc:1869 posts_as_equity::report_subtotal

## 목표

- equity 를 print(13) 위에 구현한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [equity](../rust/tests/fixtures/reports/equity/)
- fixture: [equity-filter](../rust/tests/fixtures/reports/equity-filter/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/filter-chain-order](../sot/rules/filter-chain-order.md)
