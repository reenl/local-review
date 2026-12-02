mod assets;
mod generated;
mod http;
mod ws;

pub use generated::DiffFile;
pub use generated::DiffHunk;
pub use generated::DiffRow;
pub use generated::DiffVersion;
pub use generated::DiffVersionOffer;
pub use generated::Side;
pub use http::bind;
pub use http::serve;
pub use ws::MAX_PUSHED_MESSAGE_BYTES;
