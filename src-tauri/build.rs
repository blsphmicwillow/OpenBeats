fn main() {
    // The build number is baked in with option_env!; rebuild when CI changes it.
    println!("cargo:rerun-if-env-changed=OPENBEATS_BUILD");
    tauri_build::build()
}
