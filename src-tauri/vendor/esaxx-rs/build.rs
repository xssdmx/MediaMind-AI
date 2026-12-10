#[cfg(feature = "cpp")]
#[cfg(not(target_os = "macos"))]
fn main() {
    // MediaMind patch: upstream pins `.static_crt(true)`, which forces /MT on
    // MSVC. ONNX Runtime's prebuilt static libraries use /MD, and mixing the
    // two runtimes fails the final link with LNK2005/LNK1169 (libcpmt vs
    // msvcprt). Dropping the flag lets cc follow the Rust target's CRT (/MD
    // by default), keeping every C/C++ object on the same runtime.
    cc::Build::new()
        .cpp(true)
        .flag("-std=c++11")
        .file("src/esaxx.cpp")
        .include("src")
        .compile("esaxx");
}

#[cfg(feature = "cpp")]
#[cfg(target_os = "macos")]
fn main() {
    cc::Build::new()
        .cpp(true)
        .flag("-std=c++11")
        .flag("-stdlib=libc++")
        .file("src/esaxx.cpp")
        .include("src")
        .compile("esaxx");
}

#[cfg(not(feature = "cpp"))]
fn main() {}
