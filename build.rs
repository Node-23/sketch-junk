fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "V-Ray Fila de Render");
        res.set("FileDescription", "V-Ray Fila de Render");
        if let Err(e) = res.compile() {
            println!("cargo:warning=nao foi possivel embutir o icone: {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
