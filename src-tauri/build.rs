// Build script: regenerates Tauri context on every compile.
fn main() {
    tauri_build::build();
    expose_windows_resource_to_unit_tests();
}

/// Lets the linker find the `resource.lib` that `tauri_build` has just written.
///
/// Tauri needs Common Controls v6, which Windows loads only for a program whose
/// manifest asks for it. `tauri_build` puts that manifest into the application
/// only, so the unit-test program of the library would not even start
/// (0xc0000139, STATUS_ENTRYPOINT_NOT_FOUND). Cargo has no link argument for just
/// that program: `rustc-link-arg-tests` covers only `tests/`, and
/// `rustc-link-arg` would add a second manifest to the application. So this only
/// adds a search path, and `src/lib.rs` asks for the file under `cfg(test)`.
fn expose_windows_resource_to_unit_tests() {
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "windows" && target("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-search=native={}", target("OUT_DIR"));
    }
}
