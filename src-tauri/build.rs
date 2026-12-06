fn main() {
    tauri_build::build();

    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-env-changed=WHENINROM_LINK_RESOURCES_ALL");
        if std::env::var_os("WHENINROM_LINK_RESOURCES_ALL").is_some() {
            if let Ok(out_dir) = std::env::var("OUT_DIR") {
                let resource_lib = std::path::Path::new(&out_dir).join("libresource.a");
                if resource_lib.exists() {
                    println!("cargo:rustc-link-arg={}", resource_lib.display());
                }
            }
        }
    }
}
