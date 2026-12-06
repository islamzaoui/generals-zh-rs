//! Typed INI definition tables owned by the video layer (`Video.ini`).

pub mod video;
#[cfg(test)]
mod tests;

pub use video::Video;
