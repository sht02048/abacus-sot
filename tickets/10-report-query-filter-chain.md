상태: 닫힘
의존: 01, 02, 03

## 포팅 전 동작

보고 명령 뒤 인자는 질의(limit)로 해석된다. 나란히 쓴 term 은 OR 이고 인자 하나가 토큰 하나다. 결과는 필터 체인 순서(limit → … → sort → only → display/show → head/tail)와 `--sort` 정렬로 정해진다. 혼합 통화 balance 정렬은 비교 함수가 strict weak ordering 이 아니라서 결과가 libstdc++ `std::stable_sort` 구현에 달려 있다.

- fixture 묶음: `../rust/tests/fixtures/reports/query-cases*/` — 질의 문법: OR/AND/not, 접두어 @ # % =, 정규식, expr, 구역(for/only/show), 오류
- fixture 묶음: `../rust/tests/fixtures/reports/limit-show-only*/` — limit vs show vs only, `-n`/`--depth`/`-r`/`--head`/`--tail`
- fixture 묶음: `../rust/tests/fixtures/reports/quick-reports*/` — 목록형 명령은 바깥 체인만 탐
- fixture 묶음: `../rust/tests/fixtures/reports/sort-single-commodity*/` — 단일 통화 정렬·키 여러 개·식 오류
- fixture 묶음: `../rust/tests/fixtures/reports/sort-mixed-commodity*/` — 혼합 통화 정렬(맥과 Linux 결과가 다름, Linux 가 정답)
- fixture 묶음: `../rust/tests/fixtures/reports/regex-unicode*/` — 정규식은 ICU 의미: non-ASCII 대소문자 무시, `.`·`\w` 는 코드포인트

원본 근거:
- src/query.cc:144-198 scan_identifier(인자 내 공백), 224-260 키워드, 595-697 term/unary/and/or, 700-835 구역 분할(807-808 종료어 목록)
- src/report.cc:432-531 any() 감싸기·구역→옵션, 553-600 posts_report vs posts_report_quick
- src/chain.cc:54-151 바깥 체인, 172-448 안쪽 체인
- src/value.cc:2713-2738 balance 비교 건너뛰기, 1139-1150 다른 통화 비교; src/compare.cc:20-51·166-206; src/mask.cc:333 대소문자 무시

## 목표

- 질의 파서(토큰화·우선순위·접두어·구역)와 필터 체인을 원본 순서대로 구현한다.
- `--sort` 는 libstdc++ `stable_sort` 동작(버퍼 merge sort, 짧은 구간 insertion sort)을 재현해 혼합 통화 결과까지 Linux 원본과 같게 한다.
- 정규식은 대소문자 무시·Unicode(코드포인트) 의미로 매치한다.

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture 묶음: `../rust/tests/fixtures/reports/query-cases*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/limit-show-only*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/quick-reports*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/sort-single-commodity*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/sort-mixed-commodity*/` — 전부
- fixture 묶음: `../rust/tests/fixtures/reports/regex-unicode*/` — 전부
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [rules/query-terms-or](../sot/rules/query-terms-or.md)
- [rules/filter-chain-order](../sot/rules/filter-chain-order.md)
- [decisions/mixed-commodity-sort-order](../sot/decisions/mixed-commodity-sort-order.md)
- [rules/regex-unicode-icu](../sot/rules/regex-unicode-icu.md)
- [decisions/fixtures-recorded-on-linux](../sot/decisions/fixtures-recorded-on-linux.md)

## 메모

- 합격 fixture 46개 모두 통과(query-cases 16, limit-show-only 9, quick-reports 3, sort-single-commodity 5, sort-mixed-commodity 5, regex-unicode 8).
- 목록형 `accounts`·`payees` 는 quick-reports 때문에 함께 구현했다(14 의 accounts·payees fixture 도 통과). `commodities`·`tags` 는 14 에 남긴다.
- 임시 선택: 식 파싱 오류의 caret 줄은 원본이 스트림 eof 일 때 위치를 0 으로 읽어 생략한다. Rust 는 커서가 입력 끝에 있으면 eof 로 본다(끝 글자를 읽고 더 읽지 않은 채 오류가 나는 경우는 원본과 다를 수 있음).
- 사슬에서 아직 빠진 단계(changed_value_posts, dow/by-payee, transfer_details, rewrite, inject, anon, group-by, budget/forecast, `-X` 정렬 키 변환)는 rust/ARCHITECTURE.md "이어받을 때(10 이후)" 에 적었다.
- 후속: rewrite·inject·group-by·`-X` 정렬 키 변환을 넣었다. 남은 것은 balance 의 `--unrealized`(cost baseline 경로)뿐이다.
