use std::{env, path::PathBuf, process::Command};

fn main() {
    for f in ["res/dockcast.rc", "res/dockcast.ico", "res/dockcast.manifest", "web/index.html", "web/icon.png"] {
        println!("cargo:rerun-if-changed={f}");
    }
    check_versions();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("dockcast_res.o");
    let res_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("res");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let ok = Command::new(&windres)
        .current_dir(&res_dir)
        .args(["dockcast.rc", "-O", "coff", "-o"])
        .arg(&out)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", out.display());
    } else {
        println!("cargo:warning=`{windres}` not found or failed: building without the icon/manifest/version resources (set WINDRES to a windres binary to include them)");
    }
}

/// The version lives in Cargo.toml, res/dockcast.rc (the exe's file properties) and
/// web/index.html (shown in the app). Refuse to build if they disagree.
fn check_versions() {
    let v = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let numbers = format!("{},0", v.replace('.', ","));
    let rc = std::fs::read_to_string("res/dockcast.rc").unwrap_or_default();
    let html = std::fs::read_to_string("web/index.html").unwrap_or_default();
    let mut wrong = Vec::new();
    if !(rc.contains(&format!("FILEVERSION {numbers}"))
        && rc.contains(&format!("PRODUCTVERSION {numbers}"))
        && rc.contains(&format!("\"FileVersion\", \"{v}\""))
        && rc.contains(&format!("\"ProductVersion\", \"{v}\"")))
    {
        wrong.push("res/dockcast.rc (FILEVERSION, PRODUCTVERSION and the version strings)");
    }
    if !html.contains(&format!("const APP_VERSION = '{v}';")) {
        wrong.push("web/index.html (APP_VERSION)");
    }
    if !wrong.is_empty() {
        panic!("Version {v} in Cargo.toml doesn't match: {}. Update them so they all say {v}.", wrong.join(", "));
    }
}
