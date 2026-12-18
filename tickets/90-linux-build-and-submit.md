상태: 열림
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
