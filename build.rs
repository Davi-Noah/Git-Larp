fn main() {
    println!("cargo:rerun-if-changed=icones/git-larp.ico");
    // Só dá para embutir o ícone compilando no próprio Windows.
    if !cfg!(windows) || std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut recursos = winresource::WindowsResource::new();
    recursos
        .set_icon("icones/git-larp.ico")
        .set("ProductName", "Git Larp")
        .set("FileDescription", "Git Larp")
        .set("LegalCopyright", "Davi Noah, licença MIT");
    recursos.compile().expect("não consegui embutir o ícone no executável");
}
