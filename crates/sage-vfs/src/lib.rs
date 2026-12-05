//! Virtual File System for SAGE: BIG archive reader, asset discovery, and mods mounting.

#![warn(missing_docs)]

pub mod big_archive;
pub mod discovery;

mod archives;
mod error;
mod locations;
mod path;
mod vfs;

pub use discovery::{AssetDiscoveryOptions, discover_asset_locations};
pub use error::VfsError;
pub use locations::AssetLocations;
pub use path::normalize_vfs_path;
pub use vfs::VirtualFileSystem;

#[cfg(test)]
mod tests;
