//! Movie registry entries and the byte source the player reads from.
//!
//! Ported from: `Core/GameEngine/Include/GameClient/VideoPlayer.h` (the `Video` record).

/// One `Video` record from the INI table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoEntry {
    /// Internal name the shell requests (`Video <name>`).
    pub internal_name: String,
    /// File on disk, relative to the game data root.
    pub filename: String,
    /// Authoring comment carried from the INI.
    pub comment: String,
}

impl VideoEntry {
    /// Builds an entry.
    #[must_use]
    pub fn new(
        internal_name: impl Into<String>,
        filename: impl Into<String>,
        comment: impl Into<String>,
    ) -> Self {
        Self {
            internal_name: internal_name.into(),
            filename: filename.into(),
            comment: comment.into(),
        }
    }
}

/// Where the player reads movie bytes from.
pub trait VideoSource {
    /// Reads a virtual path from the mounted assets.
    fn read(&self, virtual_path: &str) -> Option<Vec<u8>>;
}

impl VideoSource for sage_vfs::VirtualFileSystem {
    fn read(&self, virtual_path: &str) -> Option<Vec<u8>> {
        self.read(virtual_path).ok().flatten()
    }
}
