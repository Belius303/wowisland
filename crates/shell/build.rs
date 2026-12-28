//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed=../../icons/icon.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../icons/icon.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "WowIsland")
        .set("FileDescription", "WowIsland — Native Windows Shell & Dynamic Island")
        .set("LegalCopyright", "Belius303, Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
