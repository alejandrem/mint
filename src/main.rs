fn main() {
    mint::fondos::initialize_dpi_awareness();
    if let Err(error) = mint::app::run() {
        eprintln!("Mint: {error}");
        std::process::exit(1);
    }
}
