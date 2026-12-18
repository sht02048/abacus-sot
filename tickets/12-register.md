상태: 열림
의존: 01, 02, 03, 04, 10

## 포팅 전 동작

`register`(`reg`, `r`)는 posting 마다 날짜·payee·계정·금액·running total 을 register 기본 format 으로 찍는다. 열 폭·축약·여러 줄 total·기간 보고서(`-M`)·`-s`·`--dc` 가 출력 모양을 바꾼다.

- fixture: [default-formats-register](../rust/tests/fixtures/reports/default-formats-register/)
- fixture: [default-formats-dc-register](../rust/tests/fixtures/reports/default-formats-dc-register/)
- fixture: [multi-commodity-subtotal](../rust/tests/fixtures/reports/multi-commodity-subtotal/)
- fixture: [query-cases-period](../rust/tests/fixtures/reports/query-cases-period/)
- fixture 묶음: `../rust/tests/fixtures/reports/register-widths*/` — 열 폭
- fixture 묶음: `../rust/tests/fixtures/reports/abbreviation*/` — 계정 축약
- fixture 묶음: `../rust/tests/fixtures/reports/hangul-widths*/` — 한글 폭

원본 근거:
- src/report.h:1210-1243 register 기본 형식(금액 열 justify 의 누적 폭)
- src/report.cc:311-396 열 폭, 332-334 date 폭, 196-199·399-417 기간 정규화
- src/output.cc:103 format_posts::operator(), 62-97 `%/` 첫 줄/다음 줄
- src/balance.cc:580-618 여러 줄 금액

## 목표

- register 명령을 04 엔진과 register 기본 format 으로 구현한다.
- 여러 줄 금액·running total 줄 맞춤, 기간 보고서 payee 폭, `--dc` 열을 원본대로 맞춘다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats-register](../rust/tests/fixtures/reports/default-formats-register/)
- fixture: [default-formats-dc-register](../rust/tests/fixtures/reports/default-formats-dc-register/)
- fixture: [multi-commodity-subtotal](../rust/tests/fixtures/reports/multi-commodity-subtotal/)
- fixture: [query-cases-period](../rust/tests/fixtures/reports/query-cases-period/)
- fixture 묶음: `../rust/tests/fixtures/reports/register-widths*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/abbreviation*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/hangul-widths*/` — `hangul-widths-print` 제외 전부(그건 13 print)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/register-column-widths](../sot/rules/register-column-widths.md)
- [rules/account-abbreviation](../sot/rules/account-abbreviation.md)
- [rules/width-vs-codepoint](../sot/rules/width-vs-codepoint.md)
- [rules/multi-commodity-balance-output](../sot/rules/multi-commodity-balance-output.md)
- [rules/yearless-date-inference](../sot/rules/yearless-date-inference.md)
