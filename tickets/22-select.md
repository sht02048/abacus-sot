상태: 닫힘
의존: 01, 02, 03, 04, 10

## 포팅 전 동작

`select` 는 `열, … from posts where 식` 형태의 SQL 비슷한 질의를 register 식 출력으로 바꿔 찍는다.

- fixture: [select](../rust/tests/fixtures/reports/select/)

원본 근거:
- src/select.cc:93 select_command (1-450)

## 목표

- select 질의 파서를 원본 문법대로 구현하고 04 엔진으로 출력한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [select](../rust/tests/fixtures/reports/select/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/format-string-language](../sot/rules/format-string-language.md)

## 메모
- `group by` 절은 `--group-by` 옵션만 켠다. `--group-by`(post_splitter) 자체가 아직 사슬에 없어서 묶음 출력은 원본과 다르다(10 의 남은 항목).
- 후속: `--group-by`(post_splitter)를 넣어 `group by` 절도 원본처럼 묶어 찍는다(reports/group-by-* fixture).
