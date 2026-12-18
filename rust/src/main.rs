fn main() {
    std::process::exit(abacus::run(std::env::args().skip(1).collect()));
}
