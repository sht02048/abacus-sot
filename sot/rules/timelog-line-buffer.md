---
type: rule
title: timelog 의 짧은 clock 줄은 앞 줄 글자를 읽는다
description: 21바이트짜리 i/o 줄은 계정 자리를 재사용 줄 버퍼의 남은 글자에서 읽는다. 원본의 정의되지 않은 동작을 그대로 따른다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-19T03:00:00+09:00 }
tags: [journal]
---

`i`/`o` 줄은 날짜·시각(19글자) 뒤 22번째 바이트부터 계정을 읽는다. 줄이 정확히 21바이트(`o 2026/01/01 10:30:00`)면 22번째 바이트는 줄 끝 NUL 다음이라, 원본은 같은 `std::string` 버퍼에 앞 줄들이 남긴 글자를 계정 이름으로 읽는다. 앞 줄이 `i … Work:Project  Meeting` 이면 `Work:Project` 가 된다(파싱이 두 칸 앞에 NUL 을 넣었기 때문). 버퍼가 처음 커질 때(15바이트 넘는 첫 줄)는 남은 글자가 없어 빈 계정 이름 오류가 난다.

## 함정

- 일반 거래 줄도 버퍼를 덮어쓴다. posting 줄 `    Expenses:Foo  10 USD` 뒤의 짧은 clock 줄은 계정 `SD` 를 만든다([timelog-short-line-account](../../rust/tests/fixtures/journal/timelog-short-line-account/)).
- check-in 이 하나뿐이면 check-out 계정은 쓰이지 않지만, 계정은 `find_account` 로 만들어진다.
- 거래의 code 는 check-out 설명으로, 비어 있어도 넣는다. 그래서 print 가 `()` 를 찍는다([timelog-basic](../../rust/tests/fixtures/journal/timelog-basic/)).
- 설명과 메모는 탭이나 두 칸으로만 나뉜다. `Desc ; note` 처럼 한 칸이면 모두 설명이다.
- 파일 끝에 열린 check-in 은 `--now`(없으면 현재 시각)에 닫힌다. 미래 check-in 은 버린다([timelog-day-break](../../rust/tests/fixtures/journal/timelog-day-break/)).

## 강제 수단

- `rust/src/textual/timelog.rs` 의 `LineBuffer`(줄 버퍼 흉내, 첫 용량 15)
- fixture: journal/timelog-*

## 근거

- [src/textual_directives.cc:55-111](../../src/textual_directives.cc#L55) — `line + 22`, `next_element`
- [src/textual.cc:135-200](../../src/textual.cc#L135) — `getline` 으로 같은 `linebuf` 재사용
- [src/timelog.cc](../../src/timelog.cc) — 거래 만들기, day_break, close
