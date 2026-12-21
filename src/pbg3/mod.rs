//! Port of `src/pbg3/*` (PBG3 archive format, LZSS codec, file abstraction).
//!
//! Each original file is its own module, so the archive struct is addressed as
//! `crate::pbg3::Pbg3Archive::Pbg3Archive` (module and type names both match
//! the original file and class names).

#[path = "Pbg3Archive.rs"]
pub mod Pbg3Archive;
#[path = "Pbg3Reader.rs"]
pub mod Pbg3Reader;
#[path = "Pbg3Writer.rs"]
pub mod Pbg3Writer;
#[path = "MemoryPbg3Reader.rs"]
pub mod MemoryPbg3Reader;
#[path = "FileAbstraction.rs"]
pub mod FileAbstraction;
#[path = "LzEncode.rs"]
pub mod LzEncode;
#[path = "Pbg3Entry.rs"]
pub mod Pbg3Entry;
#[path = "IPbg3Reader.rs"]
pub mod IPbg3Reader;
#[path = "IPbg3Writer.rs"]
pub mod IPbg3Writer;
