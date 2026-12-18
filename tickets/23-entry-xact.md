상태: 열림
의존: 01, 02, 03, 13

## 포팅 전 동작

`entry`/`xact`/`draft` 는 인자(날짜, payee 패턴, 금액, 계정)로 비슷한 과거 거래를 찾아 새 거래 초안을 print 형식으로 찍는다. 날짜를 생략하면 `--now` 를 쓴다.

- fixture: [entry](../rust/tests/fixtures/reports/entry/)
- fixture: [xact-amount](../rust/tests/fixtures/reports/xact-amount/)

원본 근거:
- src/draft.cc:678 xact_command (1-716), src/report.cc:2250·2258·2307 명령 분기

## 목표

- draft 템플릿 해석과 과거 거래 매칭을 원본대로 구현하고 print(13)로 출력한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [entry](../rust/tests/fixtures/reports/entry/)
- fixture: [xact-amount](../rust/tests/fixtures/reports/xact-amount/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/width-vs-codepoint](../sot/rules/width-vs-codepoint.md)
