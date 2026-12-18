상태: 닫힘
의존: 01, 02, 03

## 포팅 전 동작

원본은 명령마다 화면을 하드코딩하지 않고, report.h 에 있는 기본 format 문자열을 작은 format 엔진으로 평가한 뒤 justify/truncate 로 열을 맞춘다. 열 폭은 `--columns` → `COLUMNS` → stdin tty → 80 순서로 정하고 비율 상수로 나눈다.

- fixture 묶음: `../rust/tests/fixtures/reports/format-*/` — format 문자열 언어: 단축 글자, `%/` 분할, `%$N`, `%{{..}}`, 이스케이프, 오류 문구
- fixture 묶음: `../rust/tests/fixtures/reports/register-widths*/` — 열 폭 결정 순서·비율·축소 루프·`-w`·`-M`·`--date-format`
- fixture 묶음: `../rust/tests/fixtures/reports/columns-invalid*/` — `COLUMNS=0|abc`, `--columns 0` 오류와 balance 무영향
- fixture 묶음: `../rust/tests/fixtures/reports/hangul-widths*/` — wcwidth 폭 vs 코드포인트 수
- fixture 묶음: `../rust/tests/fixtures/reports/abbreviation*/` — 계정 축약 산식과 `--truncate`·`--abbrev-len`·`--account-width`
- fixture 묶음: `../rust/tests/fixtures/reports/force-color-*/` — ANSI 색과 패딩 위치
- fixture 묶음: `../rust/tests/fixtures/reports/default-formats*/` — 기본 format 문자열로 나온 명령별 출력(`--dc` 포함)

원본 근거:
- src/format.cc:90-107 단축 글자 표, 156-451 파서(327-360 `(`/`{` 처리), 455-537 평가(516-533 min/max 판정은 코드포인트), 541-748 truncate·ABBREVIATE(673 산식, 728-733 앞쪽 `..`)
- src/unistring.h:71-80 length vs width, 110-151 extract_by_width 의 `.` 채움, 198-221 justify(ANSI 제외 폭)
- src/report.cc:311-396 열 폭 결정·비율·축소 루프, 1311-1342 ansify_if, 122-142 색 켜기 조건
- src/report.h:572-586·1210-1243·700-710·1172-1189·666-678·632-657·735-817 기본 format 문자열, 1305-1316 `--truncate`, 1350-1353 `-w`
- src/output.cc:62-97·161-191 `%/` 분할

## 목표

- format 문자열 파서·평가기를 원본 문법 그대로 구현한다(기본 format 문자열은 상수 데이터로 둔다).
- 열 폭 결정(출처 순서·비율 상수·축소 루프)과 justify/truncate(화면 폭 기준, ANSI 제외)를 구현한다.
- ABBREVIATE 를 코드 산식(counter*3) 그대로 옮긴다. 주석의 산식을 따르지 않는다.
- 색은 stdout 이 tty 이거나 `--force-color` 일 때만 켠다.
- 주의: `%{..}` 안은 값 식이 아니라 금액 리터럴로 파싱된다(`%{payee}` 는 오류). 매뉴얼·주석 설명과 다르다.
- 주의: Linux 원본의 `COLUMNS=0`/`abc` 오류 문맥은 맥 원본과 다르다(함수 인자 평가 순서 차이). Linux fixture 가 정답이다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture 묶음: `../rust/tests/fixtures/reports/format-*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/register-widths*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/columns-invalid*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/hangul-widths*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/abbreviation*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/force-color-*/` — 전부
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/format-string-language](../sot/rules/format-string-language.md)
- [rules/register-column-widths](../sot/rules/register-column-widths.md)
- [rules/width-vs-codepoint](../sot/rules/width-vs-codepoint.md)
- [rules/account-abbreviation](../sot/rules/account-abbreviation.md)
- [decisions/default-formats-as-data](../sot/decisions/default-formats-as-data.md)
- [rules/behavior-parity](../sot/rules/behavior-parity.md)
- [rules/error-output-layout](../sot/rules/error-output-layout.md)

## 메모

- 합격 기준 fixture 는 모두 통과. 검증용 최소 경로로 balance·register·print·csv 명령이 이 엔진 위에서 동작한다(필터 사슬은 limit/interval/calc/0 금액 거르기만, 나머지는 10·11·12).
- `default-formats-budget`·`-cleared`·`-prices`·`-pricedb` 는 명령 자체가 없어 실패한다(15·19·20 에서 명령만 더하면 이 엔진을 쓴다).
