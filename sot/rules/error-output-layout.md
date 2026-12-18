---
type: rule
title: 오류 출력의 맥락 줄 순서와 접두어
description: stderr 는 맥락 줄을 쌓인 순서로 찍고 Error: 를 붙인다. 초기화 오류는 접두어가 다르다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [journal, cli]
---

오류 출력은 쌓인 맥락 줄(include 체인 → 파일·줄 → 종류별 맥락)을 순서대로 찍은 뒤 `Error: ` 와 메시지를 찍는다. 환경 변수나 init 파일 처리 중(전역 scope 가 아직 없을 때)의 예외는 맥락 없이 `Exception during initialization: ` 접두어만 붙는다. 이 순서·접두어·인용 모양이 stderr 비교 대상이다.

## 함정

- 파일 경로는 상대 경로로 줘도 절대 경로로 찍는다. 어떤 문구는 따옴표가 두 겹이 된다.
- 거래 불균형 맥락은 소스 원문을 `> ` 접두로 인용하고 남은 금액과 맞출 금액(양수 posting 합)을 찍는다.
- posting 오류는 인용 줄 아래 오류 위치부터 `^` 를 찍는다. 일반 거래는 들여쓰기를 뺀 줄, 주기 거래는 원래 들여쓰기를 살린 줄을 인용한다.
- 주기 거래 불균형은 finalize 때 위치 정보가 없어 맥락 줄 순서가 일반 거래와 다르다.
- Boost lexical cast 문구 같은 라이브러리 문구도 글자 그대로 맞춘다.
- 빈 맥락 문자열은 버퍼가 비어 있을 때만 흔적 없이 사라지고, 이미 맥락이 있으면 빈 줄이 된다(`add_error_context` 의 tellp 검사). 주기 거래 불균형에서 맨 앞 `While balancing transaction` 줄이 없는 이유다([error-contexts-periodic-unbalanced](../../rust/tests/fixtures/journal/error-contexts-periodic-unbalanced/)).
- 함수 호출 문맥 `While calling function 'f (…)':` 은 이미 평가된 인자만 값으로, 아직 안 꺼낸 인자는 `<#EXPR …>`(금액은 `{3}`)로 찍는다. 인자는 함수가 꺼낼 때 평가되고 `justify` 는 GCC 의 오른쪽→왼쪽 순서(3·4·5 → 0 → 2 → 1)라 열 폭이 비면 `int(meta_width)` 가 먼저 터진다([columns-invalid](../../rust/tests/fixtures/reports/columns-invalid/)).
- `While evaluating value expression:` 아래 식은 relaxed(`3`)로 찍고, 오류 위치가 함수 인자 목록의 중간 인자면 `^` 줄이 없다(원본 `print_cons` 가 찾음 표시를 뒤 인자 결과로 덮어씀).
- 식 파싱 오류(`While parsing value expression:`)는 입력 끝을 읽다 실패하면(스트림이 eof) 위치를 0 으로 읽어 `^` 줄 대신 빈 줄이 남는다([sort-single-commodity-error](../../rust/tests/fixtures/reports/sort-single-commodity-error/), 근거 [src/parser.cc:556-572](../../src/parser.cc#L556)).

## 강제 수단

- fixture: [error-contexts](../../rust/tests/fixtures/journal/error-contexts/) — posting 오류 caret
- fixture: [error-contexts-assertion](../../rust/tests/fixtures/journal/error-contexts-assertion/) — assertion 실패 caret
- fixture: [error-contexts-periodic](../../rust/tests/fixtures/journal/error-contexts-periodic/) — 주기 거래 posting 인용(들여쓰기 유지)
- fixture: [error-contexts-periodic-unbalanced](../../rust/tests/fixtures/journal/error-contexts-periodic-unbalanced/) — 주기 거래 불균형 맥락 순서
- fixture: [error-contexts-include](../../rust/tests/fixtures/journal/error-contexts-include/) — include 체인·없는 include
- fixture: [error-contexts-pedantic](../../rust/tests/fixtures/journal/error-contexts-pedantic/) — `--pedantic` 의 빈 caret 줄
- fixture: [init-vs-cli-error](../../rust/tests/fixtures/cli/init-vs-cli-error/) — 같은 잘못된 값을 환경 변수와 명령줄로 줌
- Rust 오류 문자열 상수는 한 모듈에 모은다(예정).

## 근거

- [src/error.cc:45-66](../../src/error.cc#L45) — line_context
- [src/item.cc:504-529](../../src/item.cc#L504) — item_context
- [src/global.cc:176-188](../../src/global.cc#L176) — report_error
- [src/main.cc:191](../../src/main.cc#L191) — 초기화 예외 접두어
- [src/xact.cc:928-933](../../src/xact.cc#L928) — 불균형 맥락
- [src/textual_xacts.cc:299-303](../../src/textual_xacts.cc#L299) — 주기 거래 맥락
