#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("device not found: {0}")]
    DeviceNotFound(String),
    #[error("safety check failed: {0}")]
    SafetyCheck(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("platform error: {0}")]
    Platform(String),
}

pub type PlatformResult<T> = std::result::Result<T, PlatformError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_error_display() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file missing");
        let err = PlatformError::Io(io_err);
        assert!(err.to_string().contains("I/O error"));
        assert!(err.to_string().contains("file missing"));
    }

    #[test]
    fn device_not_found_display() {
        let err = PlatformError::DeviceNotFound("/dev/sdb".into());
        assert_eq!(err.to_string(), "device not found: /dev/sdb");
    }

    #[test]
    fn safety_check_display() {
        let err = PlatformError::SafetyCheck("not removable".into());
        assert_eq!(err.to_string(), "safety check failed: not removable");
    }

    #[test]
    fn permission_denied_display() {
        let err = PlatformError::PermissionDenied("cannot open /dev/sda".into());
        assert_eq!(err.to_string(), "permission denied: cannot open /dev/sda");
    }

    #[test]
    fn platform_error_display() {
        let err = PlatformError::Platform("disk writing not supported".into());
        assert_eq!(err.to_string(), "platform error: disk writing not supported");
    }

    #[test]
    fn from_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let err: PlatformError = io_err.into();
        match &err {
            PlatformError::Io(e) => assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied),
            other => panic!("expected Io variant, got: {other:?}"),
        }
    }

    #[test]
    fn error_is_send_sync() {
        fn assert_send<T: Send>() {}
        fn assert_sync<T: Sync>() {}
        assert_send::<PlatformError>();
        assert_sync::<PlatformError>();
    }

    #[test]
    fn result_type_alias_works() {
        let ok: PlatformResult<i32> = Ok(42);
        assert_eq!(ok.unwrap(), 42);
        let err: PlatformResult<i32> = Err(PlatformError::Platform("test".into()));
        assert!(err.is_err());
    }
}
