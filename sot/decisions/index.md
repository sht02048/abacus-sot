# 결정

* [기본 format 문자열을 데이터로 옮긴다](default-formats-as-data.md) - 명령별 기본 format 문자열을 그대로 상수로 두고 같은 format 엔진으로 평가한다.
* [용어의 정본 이름은 영어 원어](english-canonical-terms.md) - 용어는 영어 원어가 정본 이름이고 한국어는 설명용이다.
* [금액은 정확한 유리수 + 표시 자릿수](exact-rational-amounts.md) - 금액은 pure Rust 임의 정밀도 유리수로 두고 표시 자릿수 상태를 따로 둔다.
* [fixture 는 /tmp/abacus-fx/ 에서 기록](fixture-path.md) - fixture 는 고정 폴더 /tmp/abacus-fx/ 에서 기록한다. 오류에 절대 경로가 찍힌다.
* [원본 출력의 정본은 기록 파일](fixtures-are-canonical-output.md) - 원본 출력의 정본은 rust/tests/fixtures/ 의 기록 파일이다.
* [.gitignore 에 걸린 fixture 입력은 강제로 커밋한다](fixture-inputs-force-added.md) - 루트 .gitignore 의 abacus·missing·TAGS 줄이 fixture 입력을 삼키므로 git add -f 로 넣는다.
* [fixture 는 Debian 12 에서 기록](fixtures-recorded-on-linux.md) - 원본 출력 fixture 는 Debian 12 컨테이너에서 빌드한 원본으로 기록한다.
* [SoT 폴더는 종류로만 나눈다](folders-by-kind.md) - SoT 폴더는 종류(decision·term·rule)로만 나누고 영역은 tags 로 표시한다.
* [섞인 통화 정렬은 libstdc++ stable_sort 를 따른다](mixed-commodity-sort-order.md) - balance 정렬 키가 섞인 --sort 는 libstdc++ stable_sort 순서를 재현한다.
* [비정상 종료 동작은 재현하지 않음](no-replicate-pathological.md) - --script 에 없는 파일(무한 대기), --trace 비숫자(abort)는 재현하지 않는다.
* [매뉴얼보다 실행 결과](runtime-over-manual.md) - 매뉴얼과 실행 결과가 다르면 실행 결과를 따른다.
* [xml 계정 id 는 결정적인 값으로 둔다](xml-account-id.md) - 원본의 xml 계정 id/ref 는 포인터 주소라 재현할 수 없어 계정 번호 16자리 hex 로 둔다.
* [spec 은 티켓에 둔다](spec-lives-in-tickets.md) - spec 의 자리는 SoT 가 아니라 tickets/ 의 티켓이다.
* [status 는 deprecated 만 쓴다](status-deprecated-only.md) - draft·stable·verified 는 적지 않고, 따르지 않을 문서에만 status: deprecated 를 단다.
