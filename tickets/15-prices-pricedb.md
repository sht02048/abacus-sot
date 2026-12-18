상태: 닫힘
의존: 01, 02, 03, 04

## 포팅 전 동작

`prices` 와 `pricedb` 는 commodity 가격 이력을 각 기본 format 으로 찍는다(거래 cost 에서 나온 암묵 가격 포함). `pricemap` 은 가격 그래프를 graphviz 형식으로 찍는다.

- fixture: [default-formats-prices](../rust/tests/fixtures/reports/default-formats-prices/)
- fixture: [default-formats-pricedb](../rust/tests/fixtures/reports/default-formats-pricedb/)
- fixture: [pricemap](../rust/tests/fixtures/reports/pricemap/)
- 가격 시점·암묵 가격 fixture 는 numbers 영역에 있다: `../rust/tests/fixtures/numbers/price-*/`, `../rust/tests/fixtures/numbers/implicit-prices/`

원본 근거:
- src/report.h:1172-1189 prices/pricedb 기본 형식
- src/report.cc:2273-2280 명령 분기, 1579 pricemap_command

## 목표

- prices·pricedb 를 04 엔진과 기본 format 으로, pricemap 을 원본 출력대로 구현한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [default-formats-prices](../rust/tests/fixtures/reports/default-formats-prices/)
- fixture: [default-formats-pricedb](../rust/tests/fixtures/reports/default-formats-pricedb/)
- fixture: [pricemap](../rust/tests/fixtures/reports/pricemap/)
- numbers 영역의 `price-*`, `implicit-prices` fixture
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [decisions/default-formats-as-data](../sot/decisions/default-formats-as-data.md)
- [rules/price-lookup-timing](../sot/rules/price-lookup-timing.md)

## 메모

- 합격 기준 fixture 전부 통과. 선행 미구현이던 `--master-account`·`--lot-matching` 도 원본 실행 결과와 맞췄다(fixture 없음).
- `--day-break`·`--time-round` 는 timelog(`i`/`o` 줄)가 거래로 만들어질 때만 쓰이는데, 지금 Rust 는 clock 줄을 검사만 하고 거래로 만들지 않는다. timelog 를 맡은 티켓이 없어 값만 저장한 채 둔다. 질문: timelog 를 별도 티켓으로 열지? 임시 선택: 열지 않음.
- 후속(티켓 30~34 이후 정리): timelog(`i`/`o`)를 거래로 만들고 `--day-break`·`--time-round` 도 적용했다(journal/timelog-* fixture).
