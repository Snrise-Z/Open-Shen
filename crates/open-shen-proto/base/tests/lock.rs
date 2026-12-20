use std::path::Path;

#[test]
fn base_schema_matches_the_lock_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("proto/schema.lock");
    open_shen_protobuf_compiler::lock::check(&path, open_shen_proto_base::SCHEMA_LOCK);
}
