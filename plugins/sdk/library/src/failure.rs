use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unavailable,
    KeyRejected,
    CredentialsRejected,
    AccessDenied,
    NotFound,
    Contract,
    Version,
    RedirectDenied,
    Tls,
    Dns,
    Unsupported,
    DownloadDenied,
    BookNotFound,
    TooLarge,
    Incomplete,
}

impl Failure {
    pub const ALL: [Self; 15] = [
        Self::Unavailable,
        Self::KeyRejected,
        Self::CredentialsRejected,
        Self::AccessDenied,
        Self::NotFound,
        Self::Contract,
        Self::Version,
        Self::RedirectDenied,
        Self::Tls,
        Self::Dns,
        Self::Unsupported,
        Self::DownloadDenied,
        Self::BookNotFound,
        Self::TooLarge,
        Self::Incomplete,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Unavailable => "upstream_unavailable",
            Self::KeyRejected => "upstream_key_rejected",
            Self::CredentialsRejected => "upstream_credentials_rejected",
            Self::AccessDenied => "upstream_access_denied",
            Self::NotFound => "upstream_not_found",
            Self::Contract => "upstream_contract",
            Self::Version => "upstream_version",
            Self::RedirectDenied => "upstream_redirect_denied",
            Self::Tls => "upstream_tls_error",
            Self::Dns => "upstream_dns_error",
            Self::Unsupported => "upstream_unsupported",
            Self::DownloadDenied => "download_denied",
            Self::BookNotFound => "book_not_found",
            Self::TooLarge => "epub_size_limit",
            Self::Incomplete => "incomplete_epub",
        }
    }

    pub fn of(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|one| one.code() == code);
        known.unwrap_or(Self::Contract)
    }

    pub(crate) fn downloading(self) -> Self {
        if self == Self::AccessDenied {
            Self::DownloadDenied
        } else if self == Self::NotFound {
            Self::BookNotFound
        } else {
            self
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for Failure {}
