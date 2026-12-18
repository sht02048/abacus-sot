상태: 닫힘
의존: 01, 02, 10

## 포팅 전 동작

`stats` 는 기간·파일 목록(절대 경로)·고유 payee/계정 수·posting 수·미청산 수·오늘 기준 날짜 통계를 찍는다. pending 은 Uncleared 로 센다. 오늘 날짜는 `--now` 를 따른다. 파일 경로는 채점 환경의 작업 폴더(fixture 는 `/tmp/abacus-fx`)를 따른다.

- fixture: [stats](../rust/tests/fixtures/reports/stats/)

원본 근거:
- src/stats.cc:15 report_statistics::flush (1-88)
- src/report.h:610-624·1044-1059 `--now`

## 목표

- stats 를 원본 문구·정렬·셈 그대로 구현한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [stats](../rust/tests/fixtures/reports/stats/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/filter-chain-order](../sot/rules/filter-chain-order.md)
- [decisions/fixture-path](../sot/decisions/fixture-path.md)
