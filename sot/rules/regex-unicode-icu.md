---
type: rule
title: 정규식은 Unicode(ICU) 기준으로 맞춘다
description: 질의·계정 패턴의 정규식은 채점 환경(Debian 원본, ICU 연결)처럼 Unicode 문자 단위로 매치한다.
generated: { by: hermes-moa/claude-opus-5-5, at: 2026-12-18T15:40:00+09:00 }
tags: [reports, journal]
---

Debian 12 에서 빌드한 원본은 ICU 와 연결돼 정규식을 Unicode 문자 단위로 매치하고, macOS 빌드는 ICU 없이 바이트 단위로 매치한다. 채점 기대값은 Debian 원본에서 나오므로 Rust 는 Unicode 기준(대소문자 무시 포함)으로 매치한다.

## 함정

- 맥에서 기록한 결과를 기대값으로 쓰면 비ASCII 패턴(`.`, `\w`, 대소문자 무시)에서 정반대 결과가 나온다.

## 강제 수단

- fixture: [regex-unicode](../../rust/tests/fixtures/reports/regex-unicode/) — 비ASCII 계정·payee 에 대한 `.`, `\w`, 대소문자 무시 매치. 변형 `regex-unicode-*` 7개. 목록은 [index](../../rust/tests/fixtures/reports/index.md).

## 근거

- [Linux 원본과 맥 원본 비교(74개 명령)](../decisions/fixtures-recorded-on-linux.md) — 모아 분석 보고 LINUX-BUILD-result 4절
- [src/mask.h:13-25](../../src/mask.h#L13) — HAVE_BOOST_REGEX_UNICODE(ICU)일 때 Unicode 매치
