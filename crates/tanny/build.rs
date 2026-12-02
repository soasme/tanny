//! Windows gives the main thread 1 MB of stack; a deep model needs as much
//! as Linux and macOS give, so reserve what Manyan's own build reserves.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,67108864");
    }
}
