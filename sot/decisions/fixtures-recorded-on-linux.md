---
type: decision
title: fixture 는 Debian 12 에서 기록
description: 원본 출력 fixture 는 Debian 12 컨테이너에서 빌드한 원본으로 기록한다.
generated: { by: claude-code/claude-opus-5-5, at: 2026-12-18T15:10:28+09:00 }
tags: [reports, cli]
---

원본 출력 fixture 는 Debian 12 컨테이너에서 빌드한 원본으로 기록한다. 채점 환경이 Debian 12 이고, 맥북 원본과 출력이 갈릴 수 있는 곳이 확인됐기 때문이다.

## 함정

- 섞인 통화 balance 정렬은 표준 라이브러리 stable_sort 구현에 따라 순서가 달라진다(libc++ 대 libstdc++).
- `--help` 는 `man` 을 exec 하므로 man 유무에 따라 stderr 가 달라진다.
- REPL 프롬프트가 비 tty 에서 찍히는지는 링크된 줄 편집 라이브러리에 따른다.
- 맥북 실행 결과(abacus-lab)는 탐색용이다. fixture 정본으로 쓰지 않는다.

## 강제 수단

- [scripts/record-fixture.sh](../../scripts/record-fixture.sh) 는 Debian 12 컨테이너(scripts/linux/)의 원본으로만 기록한다.
- fixture 메타데이터에 기록 환경(OS, TZ, COLUMNS 미설정, stdin)을 적는다(예정).

## 근거

- [src/value.cc:2713-2738](../../src/value.cc#L2713) — balance 값 비교를 건너뛰어 정렬 결과가 구현 의존
- [src/global.cc:497-515](../../src/global.cc#L497) — `--help` 가 man 을 exec
- [src/global.cc:166-169](../../src/global.cc#L166) — REPL 프롬프트 문자열
- 분석 C 후보 10, D 후보 8·10 의 판단 항목
