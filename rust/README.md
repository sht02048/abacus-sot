실행: `RUSTUP_TOOLCHAIN=stable cargo test --release --test fixtures -- --nocapture` (영역·이름 필터 `FX=reports/bal`, 실패 목록 `FX_LIST=1`, 전부 통과 강제 `FX_STRICT=1`)
빌드: `cargo build --release --locked` → `target/release/abacus`
