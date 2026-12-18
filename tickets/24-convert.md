# 24 convert (CSV → 장부 거래)
상태: 열림
의존: 01, 02, 03, 13

## 포팅 전 동작
- 아직 fixture가 없다. 먼저 `rust/tests/fixtures/reports/convert-*/` 를 만들고 `scripts/record-fixture.sh` 로 Debian 원본 기대값을 기록한다(정상 CSV, 머리줄 이름 변형, 기존 장부와 중복 거래, 잘못된 CSV).
- 원본 근거: [src/convert.cc](../src/convert.cc), [src/csv.cc](../src/csv.cc), doc/abacus.1 의 `convert` 항목.

## 목표
`convert` 가 CSV를 읽어 `print` 형식 거래로 내는 동작을 원본과 같게 맞춘다.

## 합격 기준
- 위에서 기록한 convert fixture 전부 통과
- `scripts/check.sh` 통과

## 참조 SoT
- [sot/decisions/runtime-over-manual.md](../sot/decisions/runtime-over-manual.md)
- [sot/rules/date-parsing-formats.md](../sot/rules/date-parsing-formats.md)
- [sot/rules/commodity-precision-learned.md](../sot/rules/commodity-precision-learned.md)
