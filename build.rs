fn main() {
    // Only the tray menu draws. Without this Windows loads these into the tray too.
    for dll in ["d2d1.dll", "dwrite.dll"] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    tauri_build::build();
}
