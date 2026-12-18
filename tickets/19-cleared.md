상태: 열림
의존: 01, 02, 03, 04, 11

## 포팅 전 동작

`cleared` 는 계정마다 전체 잔액·cleared 잔액·마지막 cleared 날짜 3열을 cleared 기본 format 으로 찍는다(balance 트리 규칙 공유).

- fixture: [default-formats-cleared](../rust/tests/fixtures/reports/default-formats-cleared/)

원본 근거:
- src/report.cc:2240-2242 `#cleared` amount 식
- src/report.h:666-678 cleared 기본 형식

## 목표

- cleared 를 balance(11) 출력기와 cleared 기본 format 으로 구현한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats-cleared](../rust/tests/fixtures/reports/default-formats-cleared/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [decisions/default-formats-as-data](../sot/decisions/default-formats-as-data.md)
- [rules/balance-account-tree](../sot/rules/balance-account-tree.md)
