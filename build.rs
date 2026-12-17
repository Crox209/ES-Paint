use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=Icon.ico");
    println!("cargo:rerun-if-changed=windows.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let resource = out.join(if msvc { "icon.res" } else { "icon.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&resource)
            .arg("windows.rc")
            .status()
    } else {
        let tool = env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        });
        Command::new(tool)
            .args(["-i", "windows.rc", "-O", "coff", "-o"])
            .arg(&resource)
            .status()
    };
    assert!(status
        .expect("Windows resource compiler required")
        .success());
    println!("cargo:rustc-link-arg={}", resource.display());
}
