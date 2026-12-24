//! Native code that checks the macOS version at run time needs a function from
//! Apple's compiler runtime, which Rust does not link by itself.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let found = Command::new("clang").arg("-print-runtime-dir").output();
    let folder = found.expect("clang is needed: xcode-select --install");
    let folder = String::from_utf8_lossy(&folder.stdout);
    println!("cargo:rustc-link-search=native={}", folder.trim());
    println!("cargo:rustc-link-lib=static:-bundle=clang_rt.osx");
}
