fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    // SAFETY: build scripts run single-threaded at this point.
    unsafe {
        std::env::set_var("PROTOC", protoc);
    }
    println!("cargo:rerun-if-changed=../../protocol/deck/v1/deck.proto");
    let mut config = prost_build::Config::new();
    // The envelope holds whole messages, not boxes: its largest body is the event, which holds the
    // system snapshot. The size gap to the other bodies is by design.
    config.type_attribute(
        ".deck.v1.Envelope.body",
        "#[allow(clippy::large_enum_variant)]",
    );
    config.compile_protos(&["../../protocol/deck/v1/deck.proto"], &["../../protocol"])?;
    Ok(())
}
