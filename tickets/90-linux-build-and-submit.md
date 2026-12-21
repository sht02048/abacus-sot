상태: 닫힘
의존: 00

# 90 Linux 빌드와 제출 확인

## 포팅 전 동작
- 채점 환경: Debian 12 x86-64, Rust 1.97.1. 원본 이미지 [scripts/linux/Dockerfile](../scripts/linux/Dockerfile).
- 정렬·정규식·`--help` 등은 맥과 Linux 결과가 다르다([fixtures-recorded-on-linux](../sot/decisions/fixtures-recorded-on-linux.md)).

## 목표
- `scripts/linux/` 에 Rust 1.97.1 빌드 단계를 더하고, 컨테이너 안에서 `rust/` 를 `cargo build --release --locked` 한다.
- 그 Linux 바이너리로 전체 fixture 하네스를 돌린다.
- 제출 파일 `rust/target/release/abacus`(Linux x86-64)와 `git rev-parse HEAD` 를 확인한다.
- 언제든 다시 돌릴 수 있게 한 줄 명령(예: `scripts/linux/test.sh`)으로 만든다. 이 티켓은 제출할 때마다 다시 연다.

## 합격 기준
- Linux 컨테이너에서 빌드 성공, 전체 fixture 통과 수 보고.
- `scripts/check.sh` 통과.

## 참조 SoT
- [sot/rules/rust-cargo-project.md](../sot/rules/rust-cargo-project.md)
- [sot/decisions/fixtures-recorded-on-linux.md](../sot/decisions/fixtures-recorded-on-linux.md)

## 메모

- 한 것: `scripts/linux/Dockerfile.rust`(Debian 12 + rustup 1.97.1), `scripts/linux/test.sh`(컨테이너에서 `cargo build --release --locked` → `file` → fixture 전체 → `git rev-parse HEAD`). `rust-toolchain.toml` 은 1.97.1 고정, `Cargo.lock` 있음(의존 crate 없음), `scripts/check.sh` 통과. 소스에 플랫폼 분기(`cfg(target_os)`·`std::os`)는 없다.
- 못 한 것: 컨테이너 안 빌드. 로컬에 Linux 용 Rust 툴체인·이미지가 없고, rustup·`debian:12` 이미지를 내려받는 것은 AGENTS.md 의 인터넷 금지에 걸려 실행하지 않았다. 그래서 상태를 닫지 않는다.
- 질문: 채점 전에 사람이 네트워크가 되는 곳에서 `scripts/linux/test.sh` 를 한 번 돌려 주면 된다. (임시 선택: 맥 결과로 대신 보고, `cli/help/*` 는 `PATH` 에서 man 을 뺀 실행으로 통과 확인.)

- Debian 12 x86-64 컨테이너(Rust 1.97.1)에서 `scripts/linux/test.sh` 로 빌드·검사: fixture 407/407 통과, `rust/target/release/abacus` 는 ELF 64-bit x86-64.
- Linux 에서는 `Command` 가 없는 프로그램(man·pager)에 오류를 돌려주지 않아 PATH 를 직접 검색해 원본 문구를 찍도록 고쳤다.
