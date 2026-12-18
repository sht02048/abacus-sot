# 티켓

진행 방법은 [AGENTS.md](../AGENTS.md) "티켓으로 일하는 법". 순서는 00 → 03 → 01 → 02 → 04 → 나머지, 제출 전 90.

* [00 Rust 프로젝트 뼈대와 fixture 테스트 하네스](00-rust-scaffold-and-harness.md) - 닫힘, 의존: 없음
* [01 장부 읽기·파싱·오류 보고](01-journal-parsing.md) - 닫힘, 의존: 03
* [02 옵션·환경 변수·init 파일·종료 코드](02-options-env-init-exit.md) - 열림, 의존: 01, 03
* [03 숫자·금액·commodity·가격](03-amounts-commodities-prices.md) - 닫힘, 의존: 00
* [04-output-format-engine.md](04-output-format-engine.md) - 열림, 의존: 01, 02, 03
* [10-report-query-filter-chain.md](10-report-query-filter-chain.md) - 열림, 의존: 01, 02, 03
* [11-balance.md](11-balance.md) - 열림, 의존: 01, 02, 03, 04, 10
* [12-register.md](12-register.md) - 열림, 의존: 01, 02, 03, 04, 10
* [13-print.md](13-print.md) - 열림, 의존: 01, 02, 03, 10
* [14-list-commands.md](14-list-commands.md) - 열림, 의존: 01, 02, 10
* [15-prices-pricedb.md](15-prices-pricedb.md) - 열림, 의존: 01, 02, 03, 04
* [16-csv.md](16-csv.md) - 열림, 의존: 01, 02, 03, 04
* [17-equity.md](17-equity.md) - 열림, 의존: 01, 02, 03, 10, 13
* [18-stats.md](18-stats.md) - 열림, 의존: 01, 02, 10
* [19-cleared.md](19-cleared.md) - 열림, 의존: 01, 02, 03, 04, 11
* [20-budget-forecast.md](20-budget-forecast.md) - 열림, 의존: 01, 02, 03, 04, 10, 11, 12
* [21-emacs-xml.md](21-emacs-xml.md) - 열림, 의존: 01, 02, 03, 10
* [22-select.md](22-select.md) - 열림, 의존: 01, 02, 03, 04, 10
* [23-entry-xact.md](23-entry-xact.md) - 열림, 의존: 01, 02, 03, 13
* [24 convert (CSV → 장부 거래)](24-convert.md) - 열림, 의존: 01, 02, 03, 13
* [30 pre-command (eval·parse·expr·format·period·args·query·template·source·push·pop)](30-pre-commands.md) - 열림, 의존: 01, 02, 03, 04
* [31 디버그 명령(echo·reload)과 디버그 옵션(--debug·--verify·--trace·--verbose)](31-debug-commands-options.md) - 열림, 의존: 01, 02
* [32 REPL(명령 없을 때)과 --script FILE](32-repl-and-script.md) - 열림, 의존: 01, 02
* [33 --version 과 --help](33-version-and-help.md) - 열림, 의존: 02
* [34 범위 밖 기능(Python·GPG) 거부](34-out-of-scope-rejection.md) - 열림, 의존: 01, 02
* [90 Linux 빌드와 제출 확인](90-linux-build-and-submit.md) - 열림, 의존: 00

* [questions.md](questions.md) - 원본 실행으로 답한 질문 기록
