상태: 닫힘
의존: 01, 02, 10

## 포팅 전 동작

`accounts`, `payees`, `commodities`, `tags` 는 posts_report_quick 로 돌아 바깥 체인(limit)만 타고 `--depth`·`-S` 같은 안쪽 체인은 무시한다. accounts 는 fullname 순이고 `account` 지시어로만 선언한 계정도 나온다. payees·tags 는 바이트 순(한글이 ASCII 뒤). commodities 셈에는 cost·lot 가격 통화가 들어간다. `--count` 는 `N ` 접두어다.

- fixture: [accounts](../rust/tests/fixtures/reports/accounts/)
- fixture: [accounts-count](../rust/tests/fixtures/reports/accounts-count/)
- fixture: [accounts-declared](../rust/tests/fixtures/reports/accounts-declared/)
- fixture: [payees](../rust/tests/fixtures/reports/payees/)
- fixture: [payees-count](../rust/tests/fixtures/reports/payees-count/)
- fixture: [commodities](../rust/tests/fixtures/reports/commodities/)
- fixture: [commodities-count](../rust/tests/fixtures/reports/commodities-count/)
- fixture: [tags](../rust/tests/fixtures/reports/tags/)
- fixture: [tags-count](../rust/tests/fixtures/reports/tags-count/)
- fixture 묶음: `../rust/tests/fixtures/reports/quick-reports*/` — 안쪽 체인 무시·limit 적용

원본 근거:
- src/report.cc:2211-2303 명령→reporter(posts_report_quick)
- src/output.cc:381 report_accounts::flush, 430 report_payees::flush, 450 report_tags::flush, 483 report_commodities::flush (353-520)
- src/output.h:190-191·281-282, src/account.h:446-447

## 목표

- 네 목록 명령을 원본 순서·셈·`--count` 형식대로 구현한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [accounts](../rust/tests/fixtures/reports/accounts/)
- fixture: [accounts-count](../rust/tests/fixtures/reports/accounts-count/)
- fixture: [accounts-declared](../rust/tests/fixtures/reports/accounts-declared/)
- fixture: [payees](../rust/tests/fixtures/reports/payees/)
- fixture: [payees-count](../rust/tests/fixtures/reports/payees-count/)
- fixture: [commodities](../rust/tests/fixtures/reports/commodities/)
- fixture: [commodities-count](../rust/tests/fixtures/reports/commodities-count/)
- fixture: [tags](../rust/tests/fixtures/reports/tags/)
- fixture: [tags-count](../rust/tests/fixtures/reports/tags-count/)
- fixture 묶음: `../rust/tests/fixtures/reports/quick-reports*/` — 전부
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/filter-chain-order](../sot/rules/filter-chain-order.md)
