fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=app.rc");
        println!("cargo:rerun-if-changed=assets/app_icon.ico");
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
