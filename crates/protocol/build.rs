fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    // SAFETY: build scripts run single-threaded at this point.
    unsafe {
        std::env::set_var("PROTOC", protoc);
    }
    println!("cargo:rerun-if-changed=../../protocol/deck/v1/deck.proto");
    prost_build::compile_protos(&["../../protocol/deck/v1/deck.proto"], &["../../protocol"])?;
    Ok(())
}
