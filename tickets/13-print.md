상태: 닫힘
의존: 01, 02, 03, 10

## 포팅 전 동작

`print`(`p`)는 거래를 journal 형식으로 다시 쓴다. 계정 폭 max(36, 최장 이름), 금액 폭 12, 최소 2칸, 2-posting 같은 통화면 둘째 금액 생략, cost `@`/`@@`, 머리줄 note 는 `--columns`(COLUMNS 는 안 봄) 안이면 같은 줄 아니면 다음 줄. 계정 폭은 코드포인트 수로 잰다. 질의는 거래 단위(any)로 거른다.

- fixture: [default-formats-print](../rust/tests/fixtures/reports/default-formats-print/)
- fixture: [print-filter](../rust/tests/fixtures/reports/print-filter/)
- fixture: [print-notes-cost](../rust/tests/fixtures/reports/print-notes-cost/)
- fixture: [print-notes-default](../rust/tests/fixtures/reports/print-notes-default/)
- fixture: [hangul-widths-print](../rust/tests/fixtures/reports/hangul-widths-print/)
- fixture: [query-cases-print-not](../rust/tests/fixtures/reports/query-cases-print-not/)

원본 근거:
- src/print.cc:154-175 note 위치, 234-299 머리줄·계정 폭(295-299·318 length 로 slip 계산), 316-410 금액·생략·cost, 435-456 flush/operator()
- src/report.cc:432-531 print 계열 any() 감싸기

## 목표

- print 명령을 원본 레이아웃 규칙대로 구현한다(정렬은 코드포인트 수 기준).
- 원문 보존(주석·note 줄)의 범위는 journal 파서 티켓(01)과 경계를 맞춘다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats-print](../rust/tests/fixtures/reports/default-formats-print/)
- fixture: [print-filter](../rust/tests/fixtures/reports/print-filter/)
- fixture: [print-notes-cost](../rust/tests/fixtures/reports/print-notes-cost/)
- fixture: [print-notes-default](../rust/tests/fixtures/reports/print-notes-default/)
- fixture: [hangul-widths-print](../rust/tests/fixtures/reports/hangul-widths-print/)
- fixture: [query-cases-print-not](../rust/tests/fixtures/reports/query-cases-print-not/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/width-vs-codepoint](../sot/rules/width-vs-codepoint.md)
- [rules/query-terms-or](../sot/rules/query-terms-or.md)
- [rules/amount-output-shape](../sot/rules/amount-output-shape.md)
