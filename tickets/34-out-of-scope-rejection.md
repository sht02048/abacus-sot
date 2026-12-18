상태: 닫힘
의존: 01, 02

# 34 범위 밖 기능(Python·GPG) 거부

## 포팅 전 동작

fixture(모두 `rust/tests/fixtures/cli/` 아래):
- `out-of-scope-cli/` — `python` 명령(장부를 먼저 읽고 `Unrecognized command`), 장부 없는 `python`(장부 오류가 먼저), `--import`(`Illegal option`)
- `python-directive/` — 장부 안 `python`·`import` 지시어는 파싱 오류, 종료 코드는 오류 개수
- `version/plain` — 배너의 "without support for gpg … without Python support" 문구

원본 근거:
- src/report.cc:2206-2310 — COMMAND 목록에 python 없음
- src/textual_directives.cc:968-978 — python/import 지시어 오류
- src/global.h:189-196 — 배너의 미지원 문구

## 목표

Python·GPG 를 지원하지 않는 원본 빌드와 똑같이 동작한다. 기능을 일부만 흉내 내지 않는다.
- `python` 은 일반 모르는 명령처럼 처리한다(장부를 먼저 읽음).
- `--import` 는 모르는 옵션이다.
- `python`·`import` 지시어는 파싱 오류로 모으고, 파일 끝까지 읽은 뒤 오류 개수로 끝난다.

## 합격 기준

- `out-of-scope-cli/`, `python-directive/`, `version/plain` 이 stdout·stderr·exit_code 일치.
- `scripts/check.sh` 통과.

## 참조 SoT

- sot/rules/out-of-scope.md
- sot/rules/parse-errors-collected.md
- sot/rules/exit-code-error-count.md

## 메모

- 합격 기준 fixture 는 앞선 티켓(01·02·33)의 구현으로 이미 통과한다. 이 티켓에서 코드 변경은 없다. 맥 원본과 `python`/`import` 지시어(본문 줄, 인자 없는 `import`), `python foo`, `--import`, `--python` 을 비교해 같은 것을 확인했다.
