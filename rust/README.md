실행: `RUSTUP_TOOLCHAIN=stable cargo test --release --test fixtures -- --nocapture` (영역·이름 필터 `FX=reports/bal`, 실패 목록 `FX_LIST=1`, 전부 통과 강제 `FX_STRICT=1`)
빌드: `cargo build --release --locked` → `target/release/abacus`
툴체인: `rust-toolchain.toml` 이 채점 환경과 같은 1.97.1 로 고정한다. 그 버전이 없는 맥에서는 `RUSTUP_TOOLCHAIN=stable` 로 덮어쓴다.
Linux 확인: `scripts/linux/test.sh` — Debian 12 x86-64 컨테이너에서 `cargo build --release --locked` 후 fixture 전체를 돌리고 `git rev-parse HEAD` 를 찍는다(이미지는 `scripts/linux/Dockerfile.rust`).
맥에서만 다른 fixture: `cli/help/*` 는 `man` 이 있으면 실패한다(채점 환경에는 man 이 없다).
