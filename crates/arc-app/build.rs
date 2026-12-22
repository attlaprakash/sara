fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/sara.ico");
        println!("cargo:rerun-if-changed=assets/sara.rc");
        let _ = embed_resource::compile("assets/sara.rc", embed_resource::NONE);
    }
}
