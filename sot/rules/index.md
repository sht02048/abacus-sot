# 규칙

* [계정 축약 알고리즘은 코드 산식대로](account-abbreviation.md) - 계정 축약은 코드의 세그먼트별 가중 감소 산식을 그대로 옮긴다. 주석 산식은 틀렸다.
* [쓸 수 있는 근거](allowed-evidence.md) - 판단의 근거로 쓸 수 있는 것의 범위.
* [금액 출력 모양](amount-output-shape.md) - 부호는 접두 기호 뒤, 표시상 0 이면 commodity 없이 0, 따옴표는 print 에서만.
* [명령줄 토큰 규칙](argv-token-rules.md) - `--opt=v` 는 불린이면 값을 무시하고, 짧은 옵션 묶음은 값을 다음 argv 에서 가져온다.
* [자동 거래 금액: 무기호는 배수, 기호는 고정](auto-xact-amount-multiplier.md) - 자동 거래 템플릿 금액은 commodity 가 없으면 일치 금액의 배수, 있으면 고정 금액이다.
* [자동 거래는 정의 뒤 거래에만 적용](auto-xact-applies-after-definition.md) - 자동 거래는 거래를 journal 에 넣을 때 적용되므로 정의 앞 거래에는 영향이 없다.
* [balance 계정 트리 표시](balance-account-tree.md) - 표시할 자식이 하나인 부모는 한 줄로 합치되, 자기 posting 이 있는 부모는 따로 찍는다.
* [잔액 assertion 은 날짜 순 누계로 검사](balance-assertion-date-order.md) - `A 1 = X` 는 파일 순서가 아니라 그 posting 날짜 이하 누계로 검사한다.
* [균형 0 판정은 표시 자릿수 기준](balance-check-display-precision.md) - 거래 균형의 0 판정은 commodity 표시 자릿수로 반올림한 값으로 한다.
* [real 과 가상 posting 은 따로 균형](balance-groups-virtual.md) - real 과 [balanced virtual] posting 은 각각 0 이어야 하고, (virtual) 은 균형에서 빠진다.
* [원본과 같은 동작](behavior-parity.md) - 원본과 무엇을 같게 맞춰야 하는지에 관한 과제 조건.
* [commodity 표시 자릿수는 파일 전체에서 배운다](commodity-precision-learned.md) - posting 금액이 자릿수를 올리고 가격·cost·lot 가격은 올리지 않으며 format 은 고정한다.
* [commodity 스타일 플래그는 OR 로만 쌓인다](commodity-style-flags-accumulate.md) - 접미·띄어쓰기·천단위·소수점 쉼표 플래그는 한 번 켜지면 꺼지지 않는다.
* [convert 의 CSV 읽기는 원본 istream 동작대로](convert-csv-reading.md) - 머리줄 이름 → 열 종류는 첫 일치 마스크로 정하고, 필드 읽기의 따옴표 처리 버릇까지 그대로 옮긴다.
* [날짜 파싱: 형식 순서·구분자·오류 문구](date-parsing-formats.md) - 날짜는 정해진 형식 순서로 시도하고 `-`/`.` 을 `/` 로 바꿔 파싱하며 왕복 검증한다.
* [xact 초안은 과거 posting 을 복사 생성자로 복사한다](draft-copies-posting.md) - 복사된 posting 에는 금액 식·쓴 그대로의 cost·자기 payee 가 없어서 print 가 `@ 가격` 을 찍지 않는다.
* [표시 반올림은 이진 근사 후 half-even](display-rounding-binary-half-even.md) - 출력 반올림은 유리수를 고정밀 이진수로 바꾼 뒤 그 값을 half-even 으로 반올림한다.
* [오류 출력의 맥락 줄 순서와 접두어](error-output-layout.md) - stderr 는 맥락 줄을 쌓인 순서로 찍고 Error: 를 붙인다. 초기화 오류는 접두어가 다르다.
* [종료 코드는 0, 1, 또는 파싱 오류 개수](exit-code-error-count.md) - 성공 0, 일반 오류 1, 장부 파싱 오류면 오류 개수의 하위 8비트가 종료 코드다.
* [필터 체인 순서](filter-chain-order.md) - limit 은 계산 전에 빼고 show/only 는 계산 뒤 표시만 거른다. 목록형 명령은 바깥 체인만 탄다.
* [format 문자열 언어](format-string-language.md) - format 지시자·이스케이프·%/ 분할·%$N 참조를 원본 엔진대로 구현한다.
* [채점 방식](hidden-test-grading.md) - 채점이 무엇을 보는지에 관한 과제 조건.
* [init 파일 탐색과 --init-file 함정](init-file-lookup.md) - init 파일은 처음 발견한 하나만 읽고, `--init-file PATH` 띄어 쓴 형태만 유효하다.
* [merged 옵션 식의 오류에는 식 맥락 줄이 없다](merged-expr-no-context.md) - --amount·--total·--display-* 처럼 합쳐진 옵션 식이 실패하면 "While evaluating value expression" 줄 없이 함수·변환 맥락만 찍힌다.
* [lot 정체성은 annotation 전체로 정한다](lot-identity.md) - annotation 이 하나라도 다르면 다른 lot 이다. 사용자 값과 계산값만 근사로 맞춘다.
* [여러 통화 금액 출력](multi-commodity-balance-output.md) - 통화는 기호 바이트 순, 0 금액은 생략, 전부 0 이면 통화 없는 0 을 찍는다.
* [기존 이식 구현 금지](no-existing-ports.md) - 다른 언어로 옮긴 기존 구현에 관한 금지 조건.
* [인터넷 사용 금지](no-internet.md) - 인터넷과 외부 자료 조회에 관한 금지 조건.
* [원래 프로젝트 탐색 금지](no-origin-lookup.md) - 원래 프로젝트를 찾거나 기억에서 꺼내는 일에 관한 금지 조건.
* [숫자 구두점 해석은 commodity 상태에 달려 있다](number-punctuation-context.md) - `1,000` 의 뜻은 그 commodity 가 이미 소수점 쉼표 스타일인지에 따라 달라진다.
* [옵션 이름은 정확히 일치, 한 글자 긴 옵션은 예외](option-exact-and-single-letter.md) - 긴 옵션은 줄여 쓸 수 없지만 `--a`·`--f` 같은 한 글자 긴 옵션은 첫 글자 옵션에 연결된다.
* [옵션 적용 순서는 env → init → 명령줄](option-source-order.md) - 환경 변수 다음에 init 파일을 적용하므로 같은 옵션은 init 값이 환경 변수를 이긴다.
* [원본 수정 금지](original-read-only.md) - 원본 파일 수정과 작업 자리에 관한 조건.
* [범위 밖 기능](out-of-scope.md) - 범위 밖 기능은 그 기능 없이 빌드한 원본과 똑같이 동작한다.
* [파싱 오류는 모아 보고하고 리포트를 내지 않는다](parse-errors-collected.md) - 파싱 오류는 줄마다 잡아 계속 진행하고, 끝에 오류가 있으면 리포트 없이 종료한다.
* [pre-command 는 장부는 안 읽지만 init·env 는 읽는다](pre-command-reads-init.md) - pre-command 는 -f 없이 돌지만 init 파일 오류에는 함께 실패한다. 매뉴얼과 다르다.
* [가격은 평가 시점 이전의 최근 값](price-lookup-timing.md) - 평가 시점 이전의 가장 최근 가격을 쓰고, 같은 시각 가격은 나중 것이 이긴다.
* [질의: 나란히 쓴 term 은 OR, 인자 하나가 토큰 하나](query-terms-or.md) - 보고 질의에서 나란히 쓴 term 은 OR 다. CLI 인자 안 공백은 패턴의 일부다.
* [정규식은 Unicode(ICU) 기준으로 맞춘다](regex-unicode-icu.md) - 질의·계정 패턴의 정규식은 채점 환경(Debian 원본, ICU 연결)처럼 Unicode 문자 단위로 매치한다.
* [REPL·script 줄은 report 사본에서 돈다](repl-report-stack.md) - 줄마다 report 를 복사해 쓰고 버리므로 report 옵션은 다음 줄로 안 새지만, 전역 상태를 바꾸는 옵션은 남는다.
* [register 열 폭 계산](register-column-widths.md) - 열 폭은 --columns > COLUMNS > stdin tty > 80 순서, 비율 상수와 축소 루프를 재현한다.
* [규칙의 고정](rules-are-fixed.md) - 규칙이 대화 중 지시로 풀리는지에 관한 조건.
* [결과물의 위치와 빌드](rust-cargo-project.md) - 결과물을 어디에 두고 어떻게 빌드하는지에 관한 과제 조건.
* [SoT 의 자리](sot-location.md) - SoT 를 어디에 두는지에 관한 조건.
* [반올림 세 종류를 섞지 않는다](three-rounding-modes.md) - 표시(이진 half-even), roundto(10진 half-away), truncate(0 방향)는 서로 다르다.
* [timelog 의 짧은 clock 줄은 앞 줄 글자를 읽는다](timelog-line-buffer.md) - 21바이트짜리 i/o 줄은 계정 자리를 재사용 줄 버퍼의 남은 글자에서 읽는다. 원본의 정의되지 않은 동작을 그대로 따른다.
* [값 뺄셈은 simplify 하고 정수 − 금액은 통화를 잃는다](value-subtraction-simplify.md) - 값 뺄셈은 끝에 실제 0 → 정수 0, 한 통화 balance → amount 로 줄이고, 정수 − 통화 금액은 통화 없는 금액이 된다.
* [-V 는 한 단계, -X 는 여러 단계](valuation-v-vs-x.md) - 가격의 목표가 된 commodity 는 -V 에서 안 바뀐다. -X 는 가장 신선한 경로로 바꾼다.
* [폭은 화면 폭, print 와 min 패딩은 코드포인트](width-vs-codepoint.md) - justify/truncate 는 wcwidth 화면 폭, print 계정 정렬과 format min 패딩은 코드포인트 수.
* [연도 없는 날짜의 연도 추론](yearless-date-inference.md) - 연도 없는 날짜는 year 지시어 > --now > 오늘 순으로 연도를 정하고 뒤 둘만 월을 되감는다.
