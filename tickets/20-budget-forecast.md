상태: 열림
의존: 01, 02, 03, 04, 10, 11, 12

## 포팅 전 동작

`~ 기간` 주기 거래로 예산을 만든다. `budget` 명령은 실제·예산·차이·% 4열, `--budget`/`--unbudgeted` 는 balance·register 에 예산 거래를 끼우거나 예산 밖 계정만 남긴다. `--forecast EXPR` 은 마지막 거래 뒤로 주기 거래를 만들어 붙인다. 예산 거래는 `--now` 까지 생성된다.

- fixture: [default-formats-budget](../rust/tests/fixtures/reports/default-formats-budget/)
- fixture: [budget-balance](../rust/tests/fixtures/reports/budget-balance/)
- fixture: [budget-register](../rust/tests/fixtures/reports/budget-register/)
- fixture: [budget-unbudgeted](../rust/tests/fixtures/reports/budget-unbudgeted/)
- fixture: [forecast-register](../rust/tests/fixtures/reports/forecast-register/)

원본 근거:
- src/report.cc:2226-2234 budget 명령, src/report.h:630·1318 `--budget`/`--unbudgeted`, 906-907 forecast 옵션, 632-657 budget 기본 형식
- src/filters.cc:2087 generate_posts::add_period_xacts, 2119-2245 budget_posts, 2264-2330 forecast_posts

## 목표

- budget/forecast 필터와 budget 명령을 원본대로 구현한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats-budget](../rust/tests/fixtures/reports/default-formats-budget/)
- fixture: [budget-balance](../rust/tests/fixtures/reports/budget-balance/)
- fixture: [budget-register](../rust/tests/fixtures/reports/budget-register/)
- fixture: [budget-unbudgeted](../rust/tests/fixtures/reports/budget-unbudgeted/)
- fixture: [forecast-register](../rust/tests/fixtures/reports/forecast-register/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/filter-chain-order](../sot/rules/filter-chain-order.md)
- [decisions/default-formats-as-data](../sot/decisions/default-formats-as-data.md)
