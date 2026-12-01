//! Embed the Dalga icon and Windows PE version metadata into `dalga.exe`.
//!
//! Only active on Windows MSVC/MinGW targets; on other platforms this is a no-op
//! so the crate builds unchanged on Linux.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/brand/dalga.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/brand/dalga.ico");
        res.set("ProductName", "Dalga");
        res.set("FileDescription", "Dalga - Desktop Music Client");
        res.set("OriginalFilename", "dalga.exe");
        res.set("InternalName", "dalga");
        res.compile()
            .expect("Failed to compile Windows icon/version resources");
    }
}
