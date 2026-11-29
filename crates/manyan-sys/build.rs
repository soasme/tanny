fn main() {
    let dir = std::path::Path::new("manyan");
    for f in ["manyan.c", "manyan-std.c", "manyan.h", "manyan-std.h"] {
        println!("cargo:rerun-if-changed={}", dir.join(f).display());
    }
    cc::Build::new()
        .std("c11")
        .files([dir.join("manyan.c"), dir.join("manyan-std.c")])
        .define("MANYAN_NO_MAIN", None)
        .opt_level(2)
        .warnings(false)
        .compile("manyan");
    if !cfg!(target_os = "windows") {
        println!("cargo:rustc-link-lib=m");
    }
}
