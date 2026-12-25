fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../assets/icon.ico").set("ProductName", "Byte").set("FileDescription", "Byte's voice").set("LegalCopyright", "Mohamed Afsir");
    if let Err(e) = res.compile() {
        println!("cargo:warning=no icon: {e}");
    }
}
