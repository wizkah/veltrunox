//! Server-side audio: decoding, the real-time render engine and the output device.

mod decode;
mod engine;
mod loader;
mod memory;
mod output;
mod player;
mod source;
mod stream;
mod volume;

pub use decode::{DecodeError, append_mono, decode_blocks, decode_file, probe_file};
pub use engine::Engine;
pub use output::{AudioFiles, AudioPlayback, list_output_devices};
pub use source::{FrameSource, Hints, MemorySource, Pcm};
pub use stream::StreamSource;
pub use volume::system_volume;

/// Whether a recording is too large to play from memory and has to be streamed.
pub(crate) fn too_large_for_memory(path: &std::path::Path) -> bool {
    decode::announces_more_than(path, memory::budget(0))
}
