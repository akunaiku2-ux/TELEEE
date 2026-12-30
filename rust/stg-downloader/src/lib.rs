#![forbid(unsafe_code)]

//! Bounded download scheduling primitives and an isolated dependency spike.
//!
//! G0 implements checked range arithmetic. The optional `torrent-rqbit` feature
//! only checks that the pinned librqbit revision links and that reqwest accepts
//! an explicit rustls configuration. It never constructs a session, opens a
//! socket, or starts a transfer.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SegmentCount(u8);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DownloadError {
    InvalidSegmentCount,
    Overflow,
    NotImplemented {
        operation: &'static str,
        target_wave: &'static str,
    },
    TlsConfiguration,
}

impl SegmentCount {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 16;

    pub fn new(value: u8) -> Result<Self, DownloadError> {
        if !(Self::MIN..=Self::MAX).contains(&value) {
            return Err(DownloadError::InvalidSegmentCount);
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SegmentRange {
    pub start: u64,
    pub end_exclusive: u64,
}

impl SegmentRange {
    pub fn new(start: u64, length: u64) -> Result<Self, DownloadError> {
        if length == 0 {
            return Err(DownloadError::Overflow);
        }
        let end_exclusive = start.checked_add(length).ok_or(DownloadError::Overflow)?;
        Ok(Self {
            start,
            end_exclusive,
        })
    }
}

/// Returns a typed unsupported result instead of hiding an unimplemented
/// torrent operation behind a successful download result.
pub fn torrent_not_implemented() -> Result<(), DownloadError> {
    Err(DownloadError::NotImplemented {
        operation: "torrent transfer",
        target_wave: "G2",
    })
}

/// Returns the exact librqbit package version used by the isolated spike.
#[cfg(feature = "torrent-rqbit")]
pub const fn diagnostic_torrent_version() -> &'static str {
    librqbit::version()
}

/// Builds a reqwest client with the explicit ring + webpki-roots config from
/// `stg-net`. Built-in ambient roots and proxies are disabled. This function
/// performs no network operation and is not a production torrent configuration.
#[cfg(feature = "torrent-rqbit")]
pub fn diagnostic_tls_client() -> Result<reqwest::Client, DownloadError> {
    let tls = stg_net::client_config().map_err(|_| DownloadError::TlsConfiguration)?;
    reqwest::Client::builder()
        .tls_built_in_root_certs(false)
        .no_proxy()
        .use_preconfigured_tls(tls)
        .build()
        .map_err(|_| DownloadError::TlsConfiguration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_count_is_bounded() {
        assert_eq!(SegmentCount::new(1).map(|value| value.get()), Ok(1));
        assert_eq!(SegmentCount::new(16).map(|value| value.get()), Ok(16));
        assert_eq!(
            SegmentCount::new(0),
            Err(DownloadError::InvalidSegmentCount)
        );
        assert_eq!(
            SegmentCount::new(17),
            Err(DownloadError::InvalidSegmentCount)
        );
    }

    #[test]
    fn ranges_cannot_overflow() {
        assert_eq!(
            SegmentRange::new(10, 5).map(|range| range.end_exclusive),
            Ok(15)
        );
        assert_eq!(SegmentRange::new(u64::MAX, 2), Err(DownloadError::Overflow));
    }

    #[test]
    fn torrent_is_explicitly_unsupported() {
        assert_eq!(
            torrent_not_implemented(),
            Err(DownloadError::NotImplemented {
                operation: "torrent transfer",
                target_wave: "G2",
            })
        );
    }

    #[cfg(feature = "torrent-rqbit")]
    #[test]
    fn pinned_torrent_revision_is_linked() {
        assert_eq!(diagnostic_torrent_version(), "9.0.0-rc.0");
    }

    #[cfg(feature = "torrent-rqbit")]
    #[tokio::test]
    async fn preconfigured_tls_client_builds_without_network() -> Result<(), DownloadError> {
        let client = diagnostic_tls_client()?;
        drop(client);
        Ok(())
    }
}
