---
type: rule
title: format 문자열 언어
description: format 지시자·이스케이프·%/ 분할·%$N 참조를 원본 엔진대로 구현한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports]
---

format 지시자는 `%[-][min][.max]` 뒤에 `(expr)`, `{expr}`, 한 글자 단축, `$N`, `%%` 가 온다. `%/` 로 나누면 register 는 첫 줄/다음 줄/거래 사이, balance 는 계정 줄/합계 줄/구분선 형식이 된다. 기본 출력도 이 엔진으로 나오므로([기본 format](../decisions/default-formats-as-data.md)) 엔진을 정확히 옮긴다.

## 함정

- `.max` 만 주면 min=max 다.
- `%{...}` 안은 식이 아니라 금액 리터럴로 파싱된다. `%{payee}` 는 오류(exit 1)다. 식은 `%(...)` 로 쓴다.
- 뒤쪽 형식의 `%$N` 은 첫 형식의 N 번째 식을 복사한다.
- balance 합계는 구분선 형식 → 합계 줄 순서다. `%/` 가 없으면 합계 줄도 같은 형식에 계정 이름은 빈 문자열이다.
- 형식 끝에 `\n` 이 없으면 줄바꿈 없이 이어 붙는다. 형식 오류는 exit 1.
- `While calculating format expression:` 문맥은 calc_error(없는 이름·인자 부족 등)일 때만 붙는다. 변환 오류(`bad lexical cast`)에는 없다([format-errors-expr](../../rust/tests/fixtures/reports/format-errors-expr/), [columns-invalid](../../rust/tests/fixtures/reports/columns-invalid/)).
- `commodity`·`commodity(x)` 는 따옴표 없는 base symbol 이다(`"ABC 1"` 이 아니라 `ABC 1`). 여러 통화 balance 면 빈 문자열이다. csv 의 commodity 열이 이렇게 나온다([default-formats-csv](../../rust/tests/fixtures/reports/default-formats-csv/)).

## 강제 수단

- fixture: [format-shortcuts](../../rust/tests/fixtures/reports/format-shortcuts/) — 단축 글자 각각. 변형 `format-shortcuts-all`, `format-braces-error`, `format-braces-amount`. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- fixture: [format-split](../../rust/tests/fixtures/reports/format-split/) — `%/` 2분할·3분할. 변형 `format-split-*` 2개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).
- fixture: [format-errors](../../rust/tests/fixtures/reports/format-errors/) — 형식 오류 stderr 4개. 변형 `format-errors-*` 3개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [src/format.cc:90-107](../../src/format.cc#L90) — 단축 표
- [src/format.cc:156-451](../../src/format.cc#L156) — 파서
- [src/format.cc:455-537](../../src/format.cc#L455) — 평가
- [src/output.cc:62-97](../../src/output.cc#L62) — %/ 분할
- [src/output.cc:306-337](../../src/output.cc#L306) — 합계·구분선
- [src/post.cc:318-337](../../src/post.cc#L318), [src/value.cc:319-329](../../src/value.cc#L319) — commodity 값의 문자열은 base_symbol
