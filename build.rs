// Embeds Byte's logo and version info into the .exe, so Explorer, the Start menu,
// Settings > Apps and shortcuts all show Byte. Regenerate the logo with assets/make-icon.ps1.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Byte")
            .set("FileDescription", "Byte desktop pet")
            .set("CompanyName", "Mohamed Afsir")
            .set("LegalCopyright", "Mohamed Afsir")
            .set("OriginalFilename", "Byte.exe");
        res.compile().expect("could not embed the Windows icon (is the Windows SDK installed?)");
    }
}
