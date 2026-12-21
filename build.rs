fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/nocturne.rc");
        println!("cargo:rerun-if-changed=assets/nocturne.ico");
        embed_resource::compile("assets/nocturne.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Could not compile the Nocturne application icon");
    }
}
