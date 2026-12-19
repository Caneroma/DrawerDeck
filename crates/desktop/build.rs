use std::env;

const RESOURCE_SCRIPT: &str = "../../packaging/windows/deck-host.rc";

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/deck-host.rc");
    println!("cargo:rerun-if-changed=../../packaging/windows/deck-host.manifest");
    println!("cargo:rerun-if-changed=../../packaging/brand/open-deck.ico");

    // Cargo's [target.'cfg(windows)'.build-dependencies] follows the host, not the
    // target, so the target OS is read here. Cross builds from Linux need this too.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    embed_resource::compile(RESOURCE_SCRIPT, embed_resource::NONE)
        .manifest_required()
        .unwrap_or_else(|err| panic!("failed to embed the Windows resources: {err}"));
}
