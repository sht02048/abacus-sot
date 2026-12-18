상태: 열림
의존: 01, 02, 03, 04, 10

## 포팅 전 동작

`balance`(`bal`, `b`)는 계정 트리를 balance 기본 format 으로 찍는다. 단일 자식 합치기, 들여쓰기, 0 계정 숨김, 합계 줄·구분선 조건, 여러 통화 줄 배치, 금액 폭 20 강제가 있다.

- fixture: [default-formats](../rust/tests/fixtures/reports/default-formats/)
- fixture: [default-formats-amount-width](../rust/tests/fixtures/reports/default-formats-amount-width/)
- fixture: [default-formats-dc-balance](../rust/tests/fixtures/reports/default-formats-dc-balance/)
- fixture: [bal-value](../rust/tests/fixtures/reports/bal-value/)
- fixture: [bal-basis](../rust/tests/fixtures/reports/bal-basis/)
- fixture: [columns-invalid-balance](../rust/tests/fixtures/reports/columns-invalid-balance/)
- fixture 묶음: `../rust/tests/fixtures/reports/balance-tree*/` — 트리 합치기·필터로 빠진 부모·`--flat`·`--depth`·`-n`·`--collapse-if`·`--no-total`·`-%`·`-E`
- fixture 묶음: `../rust/tests/fixtures/reports/multi-commodity*/` — 통화별 줄·전부 0 합계·`-E`

원본 근거:
- src/report.cc:2217-2224 bal 의 amount_width=20 강제
- src/output.cc:193-230 post_account, 232-304 mark_accounts(291-294 자기 posting 판정), 306-337 합계·구분선 조건
- src/balance.cc:422-470 통화 정렬, 515-555 0 생략·`0`, 580-618 줄 배치·FIT_TO_WIDEST
- src/account.cc:400-422 들여쓰기; src/report.h:572-586 기본 형식

## 목표

- balance 명령을 04 엔진과 balance 기본 format 으로 구현한다.
- 계정 트리 표시 규칙(합치기·들여쓰기·합계 조건)과 여러 통화 출력 규칙을 원본대로 맞춘다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats](../rust/tests/fixtures/reports/default-formats/)
- fixture: [default-formats-amount-width](../rust/tests/fixtures/reports/default-formats-amount-width/)
- fixture: [default-formats-dc-balance](../rust/tests/fixtures/reports/default-formats-dc-balance/)
- fixture: [bal-value](../rust/tests/fixtures/reports/bal-value/)
- fixture: [bal-basis](../rust/tests/fixtures/reports/bal-basis/)
- fixture: [columns-invalid-balance](../rust/tests/fixtures/reports/columns-invalid-balance/)
- fixture 묶음: `../rust/tests/fixtures/reports/balance-tree*/` — 전부
- fixture: [multi-commodity](../rust/tests/fixtures/reports/multi-commodity/)
- fixture: [multi-commodity-zero-total](../rust/tests/fixtures/reports/multi-commodity-zero-total/)
- fixture: [multi-commodity-empty](../rust/tests/fixtures/reports/multi-commodity-empty/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/balance-account-tree](../sot/rules/balance-account-tree.md)
- [rules/multi-commodity-balance-output](../sot/rules/multi-commodity-balance-output.md)
- [decisions/default-formats-as-data](../sot/decisions/default-formats-as-data.md)
- [rules/amount-output-shape](../sot/rules/amount-output-shape.md)
