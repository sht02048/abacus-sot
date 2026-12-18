---
type: rule
title: 범위 밖 기능
description: 범위 밖 기능은 그 기능 없이 빌드한 원본과 똑같이 동작한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli, journal]
---

Python 연동과 GPG 는 옮기지 않는다(범위 조건 문장은 아래 README 원문 줄이 정본이다). 옮기지 않는다는 것은 "그 기능 없이 빌드한 원본" 과 똑같이 동작한다는 뜻이다. `python` 명령은 모르는 명령, `--import` 는 모르는 옵션, 장부의 `python`/`import` 지시어는 파싱 오류로 처리한다. 기능을 일부만 흉내 내면 안 된다.

## 함정

- `python` 명령은 장부를 먼저 읽은 뒤 모르는 명령 오류가 난다. `-f` 가 없으면 장부 없음 오류가 먼저 나온다.
- 지시어 오류는 파싱 오류라서 종료 코드가 [오류 개수 규칙](exit-code-error-count.md)을 따른다.
- 버전 배너에는 gpg·Python 미지원 문구가 고정으로 들어간다.

## 강제 수단

- fixture: [out-of-scope-cli](../../rust/tests/fixtures/cli/out-of-scope-cli/) — `-f t.dat python`, `python`, `--import foo.py bal`
- fixture: [python-directive](../../rust/tests/fixtures/cli/python-directive/) — `python`·`import` 지시어가 든 장부

## 근거

- [README.md 11행](../../README.md#L11)
- [src/report.cc:2206-2310](../../src/report.cc#L2206) — 명령 목록에 python 없음
- [src/textual_directives.cc:968-978](../../src/textual_directives.cc#L968) — python 지시어 오류
- [src/global.h:189-196](../../src/global.h#L189) — 버전 배너
