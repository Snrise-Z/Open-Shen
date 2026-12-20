//! Base part of the client protocol: structs, base codec, `MessageKind`, `Packet`.

// Generated reflection loops for repeated fields inside nested messages exceed six levels.
#[allow(clippy::excessive_nesting)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/base.rs"));
}

pub use generated::*;
