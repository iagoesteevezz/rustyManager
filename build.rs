//! Puts the icon, the version and the manifest in the program, and packs the languages, with the resource compiler of LLVM-MinGW.
use std::{env, fs, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=assets");
    let dir = env::var("OUT_DIR").unwrap();
    // A sixth of their size: only the language chosen is ever opened.
    for code in ["fr", "de", "it", "pt", "ja", "zh", "uk"] {
        let text = fs::read(format!("assets/lang/{code}.json")).unwrap();
        fs::write(format!("{dir}/{code}.z"), miniz_oxide::deflate::compress_to_vec(&text, 10)).unwrap();
    }
    let out = format!("{dir}/app.o");
    // The version Windows shows is the one in Cargo.toml.
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = format!("VER_NUM={},0", version.split('-').next().unwrap().replace('.', ","));
    let text = format!("VER_STR=\\\"{version}\\\"");
    let windres = format!("{}-w64-mingw32-windres", env::var("CARGO_CFG_TARGET_ARCH").unwrap());
    let done = Command::new(windres).args(["-c", "65001", "-I", "assets", "-D", &numbers, "-D", &text, "assets/app.rc", "-O", "coff", "-o", &out]).status();
    assert!(done.is_ok_and(|s| s.success()), "windres failed: run `. ./env.sh` first (see README)");
    println!("cargo::rustc-link-arg={out}");
}
