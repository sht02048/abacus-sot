상태: 닫힘
의존: 없음

# 00 Rust 프로젝트 뼈대와 fixture 테스트 하네스

## 포팅 전 동작
- fixture 형식: [scripts/record-fixture.sh](../scripts/record-fixture.sh) 머리 주석. 폴더마다 `cmd`·`env`·`stdin`·입력 파일과 기록 `stdout`·`stderr`·`exit_code`.
- fixture 는 `/tmp/abacus-fx/` 에서 기록됐다([fixture-path](../sot/decisions/fixture-path.md)).

## 목표
- `rust/` 에 Cargo 프로젝트(바이너리 `abacus`, `rust-toolchain.toml` 로 Rust 1.97.1 고정, Cargo.lock 커밋). 외부 crate 없이 시작한다.
- fixture 하네스: 폴더 내용을 `/tmp/abacus-fx/` 로 복사하고 그 안에서 빌드한 abacus 를 `cmd`·`env`·`stdin` 대로 실행해 `stdout`·`stderr`·`exit_code` 를 바이트 단위로 비교한다. 영역·이름으로 골라 돌릴 수 있고, 실패하면 차이를 짧게 보여 준다. 영역별 통과 수를 출력한다.
- 실행 방법을 `rust/README.md` 에 두 줄로 적는다.

## 합격 기준
- `cargo test` 로 하네스가 돈다(이 단계에선 fixture 가 대부분 실패해도 된다).
- `scripts/check.sh` 통과.

## 참조 SoT
- [sot/decisions/fixtures-are-canonical-output.md](../sot/decisions/fixtures-are-canonical-output.md)
- [sot/decisions/fixture-path.md](../sot/decisions/fixture-path.md)
- [sot/decisions/exact-rational-amounts.md](../sot/decisions/exact-rational-amounts.md)
- [sot/rules/rust-cargo-project.md](../sot/rules/rust-cargo-project.md)

## 메모
- 로컬에는 Rust 1.95.0 만 설치돼 있어 `RUSTUP_TOOLCHAIN=stable` 로 돌린다. rust-toolchain.toml 은 지시대로 1.97.1.
- 하네스 환경: env 파일이 없으면 TZ=UTC LANG=C HOME=/tmp/abacus-fx-home(빈 폴더)만 넘긴다.
