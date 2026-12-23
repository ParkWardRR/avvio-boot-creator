#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("not a valid ISO 9660 image: {0}")]
    InvalidIso(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("download error: {0}")]
    Download(String),
    #[error("API error: {0}")]
    ApiError(String),
    #[error("operation cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_error_display() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file missing");
        let err = Error::Io(io_err);
        let msg = err.to_string();
        assert!(msg.contains("I/O error"));
        assert!(msg.contains("file missing"));
    }

    #[test]
    fn invalid_iso_display() {
        let err = Error::InvalidIso("bad magic bytes".into());
        assert_eq!(err.to_string(), "not a valid ISO 9660 image: bad magic bytes");
    }

    #[test]
    fn unsupported_display() {
        let err = Error::Unsupported("arm32 not supported".into());
        assert_eq!(err.to_string(), "unsupported: arm32 not supported");
    }

    #[test]
    fn download_error_display() {
        let err = Error::Download("HTTP 404".into());
        assert_eq!(err.to_string(), "download error: HTTP 404");
    }

    #[test]
    fn api_error_display() {
        let err = Error::ApiError("rate limited".into());
        assert_eq!(err.to_string(), "API error: rate limited");
    }

    #[test]
    fn from_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let err: Error = io_err.into();
        match &err {
            Error::Io(e) => assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied),
            other => panic!("expected Io variant, got: {other:?}"),
        }
    }

    #[test]
    fn error_is_send_sync() {
        fn assert_send<T: Send>() {}
        fn assert_sync<T: Sync>() {}
        assert_send::<Error>();
        assert_sync::<Error>();
    }

    #[test]
    fn result_type_alias_works() {
        let ok: Result<i32> = Ok(42);
        assert_eq!(ok.unwrap(), 42);
        let err: Result<i32> = Err(Error::Unsupported("test".into()));
        assert!(err.is_err());
    }
}
