fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let window = os == "windows" || std::env::var_os("CARGO_FEATURE_LINUX_WINDOW").is_some();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(window)");
    embed_pack();
    if !window {
        return;
    }
    println!("cargo:rustc-cfg=window");
    let gnu = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "gnu";
    if std::env::var_os("CARGO_FEATURE_STATIC_LOADER").is_some() && os == "windows" && gnu {
        link_static_loader();
    }
    println!("cargo:rerun-if-changed=app.manifest");
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("the Tauri build step failed");
}

/// The static WebView2 loader comes inside the webview2-com-sys package, named for the MSVC linker.
fn link_static_loader() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let out = std::process::Command::new(env("CARGO"))
        // only what this target uses: packages for other systems may not be downloaded
        .args([
            "metadata",
            "--offline",
            "--format-version",
            "1",
            "--filter-platform",
            &env("TARGET"),
            "--manifest-path",
        ])
        .arg(std::path::Path::new(&env("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .output()
        .expect("cargo metadata");
    assert!(
        out.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).expect("cargo metadata gave no JSON");
    let manifest = meta["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "webview2-com-sys"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("webview2-com-sys is not among the dependencies");
    let arch = match env("CARGO_CFG_TARGET_ARCH").as_str() {
        "x86_64" => "x64",
        other => panic!("static-loader is only set up for x86_64, not {other}"),
    };
    let lib = std::path::Path::new(manifest)
        .with_file_name(arch)
        .join("WebView2LoaderStatic.lib");
    let out_dir = std::path::PathBuf::from(env("OUT_DIR"));
    std::fs::copy(&lib, out_dir.join("libdlp_webview2_static.a"))
        .unwrap_or_else(|e| panic!("{}: {e}", lib.display()));
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=dlp_webview2_static");
    for lib in ["version", "ole32", "advapi32", "uuid"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}

/// DLP_PACK_ZIP names the pack that goes inside the program.
fn embed_pack() {
    println!("cargo:rustc-check-cfg=cfg(embedded_pack)");
    println!("cargo:rerun-if-env-changed=DLP_PACK_ZIP");
    let Some(zip) = std::env::var_os("DLP_PACK_ZIP").filter(|v| !v.is_empty()) else {
        return;
    };
    let zip = std::path::PathBuf::from(zip);
    println!("cargo:rerun-if-changed={}", zip.display());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::copy(&zip, out.join("pack.zip")).expect("the pack zip could not be read");
    println!("cargo:rustc-cfg=embedded_pack");
}
