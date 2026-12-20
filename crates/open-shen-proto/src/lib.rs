//! The client protocol: `Version` over the enabled version crates, and first packet detection.

include!(concat!(env!("OUT_DIR"), "/facade.rs"));

mod detect;

pub use detect::{DetectError, TicketReading, detect};
pub use open_shen_proto_base::*;
pub use open_shen_protobuf::reflect::{FieldRemap, RemapError};
pub use open_shen_protobuf::{CmdId, DecodeError, Message};
#[cfg(feature = "runtime-schema")]
pub use open_shen_protobuf_compiler::runtime::{LoadError, LoadReport};

/// Older gates still report these sender names, even without their codecs in the local build.
pub fn client_entity_mark(version: &str) -> Option<u32> {
    match version {
        "v65" | "v66" | "v70" => Some(0),
        _ => open_shen_proto_base::client_entity_mark(version),
    }
}
