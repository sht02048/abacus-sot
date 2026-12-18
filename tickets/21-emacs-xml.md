상태: 닫힘
의존: 01, 02, 03, 10

## 포팅 전 동작

`emacs`(=`lisp`)는 거래를 S-식으로 찍는다(파일 경로·줄 번호·시각·상태 포함). `xml` 은 commodity·계정 트리·거래를 XML 로 찍는데 계정 `id`/`ref` 가 포인터 주소라 실행마다 바뀔 수 있다. 그래서 xml 은 fixture 로 기록하지 않았다(비교하려면 id 정규화 필요).

- fixture: [emacs](../rust/tests/fixtures/reports/emacs/)

원본 근거:
- src/emacs.cc:71 format_emacs_posts::operator() (1-127)
- src/ptree.cc:39 format_ptree::flush (1-85)

## 목표

- emacs/lisp 출력을 원본대로 구현한다. xml 은 구조를 맞추고 id 는 결정적인 값으로 둔다(채점이 id 를 비교하면 맞출 수 없음 — 판단 필요).

## 합격 기준

- 아래 fixture 가 모두 통과한다(stdout·stderr·exit_code 바이트 비교, 각 폴더의 `cmd`·`env`·`stdin` 조건 그대로).
- fixture: [emacs](../rust/tests/fixtures/reports/emacs/)
- `scripts/check.sh` 가 통과한다.

## 참조 SoT

- [decisions/no-replicate-pathological](../sot/decisions/no-replicate-pathological.md)
- [decisions/fixture-path](../sot/decisions/fixture-path.md)

## 메모
- xml 의 계정 `id`/`ref` 는 원본처럼 포인터 주소를 쓸 수 없어 계정 arena 번호를 16자리 hex 로 찍는다(임시 선택). 채점이 id 값을 비교하면 맞출 수 없다 — 사람 판단 필요. id 를 지운 비교로는 원본과 같다(커밋 시점 수동 확인).
- emacs 의 기본 날짜 `(HIGH LOW 0)` 와 `--lisp-date-format epoch` 는 원본이 지역 시각 `mktime` 을 쓴다. Rust 는 시간대를 다루지 않아 UTC 로 계산한다. fixture 하네스와 채점이 `TZ=UTC` 라 같은 값이다.
