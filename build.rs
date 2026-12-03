fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icono.ico");
        if let Err(e) = res.compile() {
            eprintln!("Error al incrustar icono en Windows: {}", e);
            std::process::exit(1);
        }
    }
}
