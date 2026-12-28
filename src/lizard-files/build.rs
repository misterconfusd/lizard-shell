use std::{env, path::PathBuf, process::Command};

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let xml = "/usr/share/wayland-protocols/stable/xdg-shell/xdg-shell.xml";
    let hdr = out_dir.join("xdg-shell-client-protocol.h");
    let code = out_dir.join("xdg-shell-client-protocol.c");

    assert!(Command::new("wayland-scanner")
        .args(["client-header", xml, hdr.to_str().unwrap()])
        .status()
        .unwrap()
        .success());
    assert!(Command::new("wayland-scanner")
        .args(["private-code", xml, code.to_str().unwrap()])
        .status()
        .unwrap()
        .success());

    cc::Build::new()
        .file("src/wl_bridge.c")
        .file(&code)
        .include(&out_dir)
        .warnings(false)
        .cargo_metadata(false)
        .compile("wl_bridge");
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=wl_bridge");

    println!("cargo:rustc-link-lib=wayland-client");
    println!("cargo:rustc-link-lib=xkbcommon");
    println!("cargo:rerun-if-changed=src/wl_bridge.c");
}
