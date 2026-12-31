//! Everything that can go wrong with GitHub.

/// What went wrong, as a word that the window turns into a sentence.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("signed_out")]
    SignedOut,
    #[error("bad_token")]
    BadToken,
    #[error("no_tool")]
    NoTool,
    #[error("offline")]
    Offline,
    #[error("forbidden")]
    Forbidden,
    #[error("limit")]
    Limit,
    #[error("not_found")]
    NotFound,
    #[error("name_taken")]
    NameTaken,
    #[error("bad_name")]
    BadName,
    #[error("no_message")]
    NoMessage,
    #[error("expired")]
    Expired,
    #[error("denied")]
    Denied,
    #[error("busy")]
    Busy,
    #[error("not_linked")]
    NotLinked,
    #[error("already_linked")]
    AlreadyLinked,
    /// The repository has no versions.
    #[error("empty")]
    Empty,
    #[error("not_empty")]
    NotEmpty,
    #[error("no_project")]
    NoProject,
    /// The file is there, but it is no project.
    #[error("damaged")]
    Damaged,
    #[error("remote_newer")]
    RemoteNewer,
    #[error("nothing_changed")]
    NothingChanged,
    #[error("changes_first")]
    ChangesFirst,
    #[error("stale")]
    Stale,
    #[error("too_large")]
    TooLarge,
    #[error("{0}")]
    Other(String),
}

impl From<git2::Error> for Problem {
    fn from(e: git2::Error) -> Self {
        use git2::{ErrorClass, ErrorCode};
        match (e.code(), e.class()) {
            (ErrorCode::Auth, _) => Self::SignedOut,
            (ErrorCode::NotFastForward, _) => Self::RemoteNewer,
            (_, ErrorClass::Net | ErrorClass::Os) => Self::Offline,
            (_, ErrorClass::Http) if e.message().contains("401") => Self::SignedOut,
            (_, ErrorClass::Http) if e.message().contains("403") => Self::Forbidden,
            (_, ErrorClass::Http) if e.message().contains("404") => Self::NotFound,
            _ => Self::Other(e.message().to_string()),
        }
    }
}
