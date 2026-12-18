상태: 닫힘
의존: 01, 02, 03, 04

## 포팅 전 동작

`csv` 는 posting 마다 csv 기본 format 으로 한 줄씩 찍는다. `quoted()` 는 `"` 를 `\"` 로 바꾸고(RFC 식 아님), 수량은 콤마 없는 최소 소수, note 줄바꿈은 `\n` 두 글자, `--dc` 는 열을 바꾼다.

- fixture: [default-formats-csv](../rust/tests/fixtures/reports/default-formats-csv/)
- fixture: [default-formats-dc-csv](../rust/tests/fixtures/reports/default-formats-dc-csv/)
- fixture: [csv-quotes](../rust/tests/fixtures/reports/csv-quotes/)

원본 근거:
- src/report.h:700-710 csv 기본 형식, 735-817 `--dc`
- src/report.cc:1180-1222 quoted/quoted_rfc/join, 1120-1129·1352-1360 quantity/commodity

## 목표

- csv 명령을 04 엔진과 기본 format 으로 구현하고 quoted/join/quantity 함수를 원본대로 맞춘다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats-csv](../rust/tests/fixtures/reports/default-formats-csv/)
- fixture: [default-formats-dc-csv](../rust/tests/fixtures/reports/default-formats-dc-csv/)
- fixture: [csv-quotes](../rust/tests/fixtures/reports/csv-quotes/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [decisions/default-formats-as-data](../sot/decisions/default-formats-as-data.md)
- [rules/format-string-language](../sot/rules/format-string-language.md)

## 메모

- 합격 기준 fixture 는 앞선 티켓에서 이미 통과했다. 원본 실행과 비교하다 찾은 차이 하나를 고쳤다: `commodity`·`commodity(x)` 는 따옴표 없는 base symbol 이다(`"ABC 1"` 이 아니라 `ABC 1`), 그리고 post 의 `commodity(x)` 는 인자를 쓴다(여러 통화 balance 면 빈 문자열).
