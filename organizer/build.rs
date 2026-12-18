fn main() {
    println!("cargo:rerun-if-changed=organizer.rc");
    println!("cargo:rerun-if-changed=assets/organizer.ico");
    // No-op when the target is not Windows.
    embed_resource::compile("organizer.rc", embed_resource::NONE).manifest_optional().unwrap();
}
