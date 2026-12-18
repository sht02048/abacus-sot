---
type: decision
title: .gitignore 에 걸린 fixture 입력은 강제로 커밋한다
description: 루트 .gitignore 의 abacus·missing·TAGS 줄이 fixture 입력을 삼키므로 git add -f 로 넣는다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T00:30:00+09:00 }
tags: [cli, reports]
---

원본 저장소의 루트 `.gitignore` 는 `abacus`(빌드 산출물), `missing`, `TAGS` 를 무시한다. 맥 git 은 대소문자를 무시하므로 `tags` 폴더도 걸린다. 그래서 `home/.config/abacus/abacusrc` 같은 fixture 입력과 `init-file-errors/missing`·`manual-names/tags`·`reports/tags` 사례가 커밋되지 않고 기록한 체크아웃에만 남았다. 원본 `.gitignore` 는 고치지 않고, 이런 파일은 `git add -f` 로 넣는다.

## 함정

- 입력 파일만 빠지면 fixture 가 엉뚱한 init 파일을 읽어 실패한다([init-search-order/config](../../rust/tests/fixtures/cli/init-search-order/config/)). 기대 출력은 맞는데 코드가 틀린 것처럼 보인다.
- 새 fixture 를 기록한 뒤 `git status --ignored rust/tests/fixtures` 로 빠진 파일이 없는지 본다.

## 근거

- [.gitignore](../../.gitignore) — `abacus`, `missing`, `TAGS` 줄
