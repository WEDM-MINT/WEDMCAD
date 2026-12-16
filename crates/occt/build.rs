fn main() {
    cc::Build::new()
        .cpp(true)
        .file("shim.cpp")
        .include(std::env::var("OCCT_INCLUDE").unwrap_or_else(|_| "/usr/include/opencascade".into()))
        .flag("-std=c++17")
        .flag_if_supported("-w")
        .opt_level(2)
        .compile("bryly_occt");
    for l in [
        "TKernel", "TKMath", "TKG2d", "TKG3d", "TKGeomBase", "TKBRep", "TKGeomAlgo", "TKTopAlgo", "TKPrim", "TKBO",
        "TKBool", "TKFillet", "TKOffset", "TKMesh", "TKShHealing", "TKXSBase", "TKSTEP", "TKSTEPBase", "TKSTEPAttr",
        "TKSTEP209", "TKFeat", "TKSTL",
    ] {
        println!("cargo:rustc-link-lib=dylib={}", l);
    }
    println!("cargo:rerun-if-changed=shim.cpp");
    println!("cargo:rerun-if-env-changed=OCCT_INCLUDE");
}
