//! Local observer archive; the simulation never reads this database.
mod checkpoint;
mod lifecycle;
pub use lifecycle::{conclude, status, Conclusion, InitialMetadata, WorldState, WorldStatus};
mod session;
mod social;
mod store;
pub use checkpoint::Checkpoint;
pub use session::Session;
use sha2::{Digest, Sha256};
pub use social::{CommunityRow, SocialFilter, SocialRow};
pub use store::{EventRow, Reader, Store};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub(crate) fn fail(message: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    std::io::Error::other(message.into()).into()
}
pub(crate) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(crate) fn engine_id() -> String {
    format!(
        "{}:{}",
        env!("HISTORY_ENGINE_ID"),
        sim_core::history::execution_flavor()
    )
}
pub(crate) fn integer(n: u64) -> Result<i64> {
    Ok(i64::try_from(n)?)
}

#[cfg(test)]
mod tests;
