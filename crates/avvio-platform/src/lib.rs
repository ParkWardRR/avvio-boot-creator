pub mod device;
pub mod disk;
mod error;
pub mod format;
pub mod safety;

pub use device::{BlockDevice, list_removable_devices};
pub use disk::{DiskWriter, open_disk, open_file_as_disk};
pub use error::{PlatformError, PlatformResult};
pub use format::{format_ntfs, has_mkfs_ntfs, recommended_ntfs_cluster_size};
pub use safety::{DriveRisk, RiskLevel, assess_drive, format_risk_report};
