fn main() {
    // The prebuilt ONNX Runtime CoreML objects reference compiler-rt builtins
    // (e.g. ___isPlatformVersionAtLeast) that Rust's `-nodefaultlibs` link
    // doesn't pull in, so release/LTO links fail. Link clang's runtime explicitly.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && std::env::var_os("CARGO_FEATURE_AI").is_some()
    {
        if let Ok(clang) = std::process::Command::new("xcrun")
            .args(["--find", "clang"])
            .output()
        {
            let clang = String::from_utf8_lossy(&clang.stdout).trim().to_string();
            if let Ok(out) = std::process::Command::new(clang)
                .arg("-print-runtime-dir")
                .output()
            {
                let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !dir.is_empty() {
                    println!("cargo:rustc-link-search=native={dir}");
                    println!("cargo:rustc-link-lib=static=clang_rt.osx");
                }
            }
        }
    }

    tauri_build::build()
}
