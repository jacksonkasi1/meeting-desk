//! Links the Swift engine that scripts/build-app.sh builds from
//! native/fluid. Without it the worker still compiles, for tests and lints,
//! and answers that it cannot run anything.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(engine)");
    println!("cargo:rerun-if-env-changed=MD_FLUID_LIB_DIR");
    let Ok(dir) = std::env::var("MD_FLUID_LIB_DIR") else {
        return;
    };
    let library = Path::new(&dir).join("libMDFluid.a");
    assert!(library.is_file(), "{} is missing", library.display());
    println!("cargo:rerun-if-changed={}", library.display());
    println!("cargo:rustc-cfg=engine");
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=static=MDFluid");
    println!("cargo:rustc-link-lib=c++");
    let ask = |tool: &str, args: &[&str]| {
        let out = Command::new(tool).args(args).output().expect(tool).stdout;
        String::from_utf8(out).expect(tool).trim().to_owned()
    };
    let sdk = ask("xcrun", &["--sdk", "macosx", "--show-sdk-path"]);
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    let swift = ask("xcrun", &["--find", "swiftc"]);
    let tools = Path::new(&swift).parent().and_then(Path::parent);
    let tools = tools.expect("the Swift toolchain").join("lib/swift/macosx");
    println!("cargo:rustc-link-search=native={}", tools.display());
    // Swift is a part of macOS.
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
