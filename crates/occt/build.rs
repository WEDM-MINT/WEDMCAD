fn main() {
    let z = |n: &str| std::env::var(n).unwrap_or_default();
    println!("cargo:rerun-if-changed=shim.cpp");
    println!("cargo:rerun-if-env-changed=OCCT_INCLUDE");
    println!("cargo:rerun-if-env-changed=OCCT_LIB");
    let windows = z("CARGO_CFG_TARGET_OS") == "windows";
    let mut c = cc::Build::new();
    c.cpp(true)
        .file("shim.cpp")
        .include(std::env::var("OCCT_INCLUDE").unwrap_or_else(|_| "/usr/include/opencascade".into()))
        .flag("-std=c++17")
        .flag_if_supported("-w")
        .opt_level(2);
    // (#25) Windows: duzo szablonow w jednym pliku przekracza zwykly limit sekcji pliku .obj
    // _USE_MATH_DEFINES: bez tego naglowki Windowsa nie daja M_PI
    if windows { c.flag("-Wa,-mbig-obj").define("_USE_MATH_DEFINES", None); }
    c.compile("bryly_occt");
    // OCCT_LIB: folder bibliotek OpenCASCADE poza systemem (Windows: github/paczka_windows.sh)
    if !z("OCCT_LIB").is_empty() { println!("cargo:rustc-link-search=native={}", z("OCCT_LIB")); }
    for l in [
        "TKernel", "TKMath", "TKG2d", "TKG3d", "TKGeomBase", "TKBRep", "TKGeomAlgo", "TKTopAlgo", "TKPrim", "TKBO",
        "TKBool", "TKFillet", "TKOffset", "TKMesh", "TKShHealing", "TKXSBase", "TKSTEP", "TKSTEPBase", "TKSTEPAttr",
        "TKSTEP209", "TKFeat", "TKSTL",
    ] {
        println!("cargo:rustc-link-lib=dylib={}", l);
    }
}
