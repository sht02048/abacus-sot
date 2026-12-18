---
type: rule
title: 옵션 적용 순서는 env → init → 명령줄
description: 환경 변수 다음에 init 파일을 적용하므로 같은 옵션은 init 값이 환경 변수를 이긴다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [cli]
---

옵션은 환경 변수, init 파일, 명령줄 순서로 적용된다. 매뉴얼은 명령줄이 환경 변수를 이긴다고만 적지만, init 파일이 환경 변수보다 나중이라 같은 옵션은 init 값이 이긴다. 이 순서를 바꾸면 env·init 조합 테스트에서 틀린다.

## 함정

- 환경 변수 이름은 `ABACUS_` 뒤를 소문자로, `_` 를 `-` 로 바꿔 긴 옵션 이름으로 쓴다. 모르는 이름은 조용히 무시한다.
- 불린 옵션은 값과 상관없이 켜진다. 빈 값은 빈 문자열 그대로 넘어간다.
- 옛 이름(`ABACUS`, `ABACUS_INIT`, `PRICE_HIST`, `PRICE_EXP`)은 새 이름이 없을 때만 적용된다.
- `--args-only` 면 env 와 init 을 읽지 않는다.
- 빈 `ABACUS_FILE=` 은 빈 경로 하나가 되고, 오류 경로는 현재 폴더 뒤에 `/` 가 붙는다(`"/tmp/abacus-fx/"`).
- 초기화 단계 오류는 맥락 줄 없이 `Exception during initialization: ` 만 찍지만, init 파일 안의 파싱 오류는 장부 오류처럼 찍고 종료 코드는 오류 개수다.

## 강제 수단

- fixture: [option-sources](../../rust/tests/fixtures/cli/option-sources/) — env만·env+init·env+init+cli·`--args-only` 4개와 옛 이름 2개(+ ABACUS_INIT_FILE·ABACUS_FILE·빈 값·불린·모르는 이름)

## 근거

- [src/global.cc:58-84](../../src/global.cc#L58) — 생성자의 적용 순서
- [src/global.cc:405-433](../../src/global.cc#L405) — 환경 변수와 옛 이름
- [src/option.cc:119-146](../../src/option.cc#L119) — process_environment
