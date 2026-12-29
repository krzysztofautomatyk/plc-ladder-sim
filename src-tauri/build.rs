// Build script: regenerates Tauri context on every compile.
fn main() {
    // Also links the Windows manifest into the unit-test program (since 2.8), which does not start without it.
    tauri_build::build();
}
