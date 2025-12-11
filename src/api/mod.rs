pub mod client;
pub mod error;

pub use client::{ProxmoxClient, VmIpInfo, VmIpEntry};
pub use error::ApiError;
