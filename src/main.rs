fn main() {
    if let Err(error) = mint::app::run() {
        eprintln!("Mint: {error}");
        std::process::exit(1);
    }
}
