---
type: rule
title: init 파일 탐색과 --init-file 함정
description: init 파일은 처음 발견한 하나만 읽고, `--init-file PATH` 띄어 쓴 형태만 유효하다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli]
---

init 파일은 정해진 탐색 순서에서 처음 존재하는 하나만 읽는다(매뉴얼에 없는 현재 디렉터리 `./.abacusrc` 포함). 경로 지정은 main 진입 직후 argv 조기 스캔에서 정확히 `--init-file` 다음 argv 만 잡는다. 그래서 `--init-file=PATH` 와 `-i PATH` 는 오류 없이 받아들여지지만 기본 탐색 결과를 읽는다.

## 함정

- `ABACUS_INIT_FILE`/`ABACUS_INIT` 은 동작한다. 지정한 파일이 없으면 초기화 오류로 exit 1 이다.
- init 파일에 거래·자동·주기 거래가 있으면 오류다. init 안 옵션 오류는 장부 오류 형식과 개수 규칙을 따른다.
- 테스트 하네스는 HOME·XDG_CONFIG_HOME·cwd 를 고정해야 한다.

## 강제 수단

- fixture: [init-search-order](../../rust/tests/fixtures/cli/init-search-order/) — XDG·config·HOME·cwd 4개
- fixture: [init-file-forms](../../rust/tests/fixtures/cli/init-file-forms/) — `--init-file PATH`·`=PATH`·`-i` 3개
- fixture: [init-file-errors](../../rust/tests/fixtures/cli/init-file-errors/) — 없는 init·거래 든 init 2개(+ init 안의 잘못된 옵션)

## 근거

- [src/global.cc:128-163](../../src/global.cc#L128) — read_init 탐색 순서
- [src/global.cc:556](../../src/global.cc#L556) — 조기 스캔 정확 일치
- [src/global.h:220-226](../../src/global.h#L220) — init_file_ 은 조기 스캔 값만
- [src/global.cc:111-124](../../src/global.cc#L111) — 거래 금지
