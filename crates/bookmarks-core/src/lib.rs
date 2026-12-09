//! Synthetic local domain core. No persistence, authentication, networking or capture.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use url::Url;

const MAX_URL: usize = 8192;
const MAX_TITLE: usize = 512;
const MAX_BOOKMARKS: usize = 100_000;
const MAX_ATTEMPTS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidUrl,
    InvalidTitle,
    Limit,
    Missing,
    Conflict,
    InvalidTransition,
    StaleAttempt,
}

#[derive(Clone, PartialEq, Eq)]
pub struct SavedUrl {
    original: String,
    canonical: String,
}

impl SavedUrl {
    /// Conservative web URL identity, not a fetch authorization or an SSRF filter.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        if raw.is_empty()
            || raw.len() > MAX_URL
            || raw
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        {
            return Err(Error::InvalidUrl);
        }
        let (scheme, rest) = raw.split_once("://").ok_or(Error::InvalidUrl)?;
        if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
            return Err(Error::InvalidUrl);
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') {
            return Err(Error::InvalidUrl);
        }
        let parsed = Url::parse(raw).map_err(|_| Error::InvalidUrl)?;
        if parsed.host().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(Error::InvalidUrl);
        }
        // Preserve path, query and fragment spelling exactly. The parser validates
        // and canonicalizes authority only; signed or unusual URLs remain distinct.
        let suffix = &rest[authority.len()..];
        let host = parsed.host_str().ok_or(Error::InvalidUrl)?;
        let port = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
        let suffix = if suffix.is_empty() { "/" } else { suffix };
        let canonical = format!("{}://{}{}{}", parsed.scheme(), host, port, suffix);
        Ok(Self {
            original: raw.into(),
            canonical,
        })
    }
    pub fn original(&self) -> &str {
        &self.original
    }
    pub fn canonical(&self) -> &str {
        &self.canonical
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BookmarkId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveResult {
    Created(BookmarkId),
    Existing(BookmarkId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    Html,
    Pdf,
    Image,
    Warc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Timeout,
    ResourceLimit,
    Unavailable,
    Integrity,
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    ReportedComplete,
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatState {
    Queued,
    Running,
    ReportedComplete,
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureStatus {
    Queued,
    Processing,
    ReportedComplete,
    Partial,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Attempt {
    scope: Arc<()>,
    bookmark: BookmarkId,
    format: Format,
    number: u8,
}

struct Capture {
    state: FormatState,
    attempts: u8,
}

pub struct Bookmark {
    url: SavedUrl,
    title: String,
    revision: u64,
    captures: BTreeMap<Format, Capture>,
}

impl Bookmark {
    pub fn url(&self) -> &SavedUrl {
        &self.url
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn format_state(&self, format: Format) -> Option<FormatState> {
        self.captures.get(&format).map(|c| c.state)
    }
    /// A report is not proof of artifact integrity; no verified-preserved state exists yet.
    pub fn capture_status(&self) -> Option<CaptureStatus> {
        if self.captures.is_empty() {
            return None;
        }
        if self
            .captures
            .values()
            .any(|c| c.state == FormatState::Running)
        {
            return Some(CaptureStatus::Processing);
        }
        if self
            .captures
            .values()
            .any(|c| c.state == FormatState::Queued)
        {
            return Some(CaptureStatus::Queued);
        }
        let successes = self
            .captures
            .values()
            .filter(|c| c.state == FormatState::ReportedComplete)
            .count();
        Some(if successes == self.captures.len() {
            CaptureStatus::ReportedComplete
        } else if successes > 0 {
            CaptureStatus::Partial
        } else {
            CaptureStatus::Failed
        })
    }
}

fn validate_title(title: &str) -> Result<(), Error> {
    if title.trim().is_empty() || title.len() > MAX_TITLE || title.chars().any(char::is_control) {
        Err(Error::InvalidTitle)
    } else {
        Ok(())
    }
}

/// Single-owner, process-local fixture. Caller must establish actual authorization
/// before exposing a future adapter. IDs and attempt tokens are local handles only.
#[derive(Default)]
pub struct Library {
    scope: Arc<()>,
    next: u64,
    records: BTreeMap<BookmarkId, Bookmark>,
    urls: BTreeMap<String, BookmarkId>,
}

impl Library {
    pub fn len(&self) -> usize {
        self.records.len()
    }
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
    pub fn get(&self, id: BookmarkId) -> Option<&Bookmark> {
        self.records.get(&id)
    }

    pub fn save(&mut self, raw: &str, title: &str) -> Result<SaveResult, Error> {
        let url = SavedUrl::parse(raw)?;
        validate_title(title)?;
        if let Some(id) = self.urls.get(url.canonical()) {
            // A repeated import never overwrites the existing title or state.
            return Ok(SaveResult::Existing(*id));
        }
        if self.records.len() >= MAX_BOOKMARKS {
            return Err(Error::Limit);
        }
        let next = self.next.checked_add(1).ok_or(Error::Limit)?;
        let id = BookmarkId(next);
        self.urls.insert(url.canonical().into(), id);
        self.records.insert(
            id,
            Bookmark {
                url,
                title: title.into(),
                revision: 1,
                captures: BTreeMap::new(),
            },
        );
        self.next = next;
        Ok(SaveResult::Created(id))
    }

    pub fn rename(&mut self, id: BookmarkId, revision: u64, title: &str) -> Result<u64, Error> {
        validate_title(title)?;
        let record = self.records.get_mut(&id).ok_or(Error::Missing)?;
        if record.revision != revision {
            return Err(Error::Conflict);
        }
        if record.title == title {
            return Ok(revision);
        }
        let next = revision.checked_add(1).ok_or(Error::Limit)?;
        record.title = title.into();
        record.revision = next;
        Ok(next)
    }

    /// Request formats independently of successful bookmark storage.
    pub fn request_capture(&mut self, id: BookmarkId, formats: &[Format]) -> Result<(), Error> {
        if formats.is_empty() || formats.len() > 4 {
            return Err(Error::Limit);
        }
        let formats: BTreeSet<_> = formats.iter().copied().collect();
        let b = self.records.get_mut(&id).ok_or(Error::Missing)?;
        for format in formats {
            b.captures.entry(format).or_insert(Capture {
                state: FormatState::Queued,
                attempts: 0,
            });
        }
        Ok(())
    }

    pub fn start(&mut self, id: BookmarkId, format: Format) -> Result<Attempt, Error> {
        let scope = Arc::clone(&self.scope);
        let c = self.capture_mut(id, format)?;
        if c.state != FormatState::Queued {
            return Err(Error::InvalidTransition);
        }
        if c.attempts >= MAX_ATTEMPTS {
            return Err(Error::Limit);
        }
        c.attempts += 1;
        c.state = FormatState::Running;
        Ok(Attempt {
            scope,
            bookmark: id,
            format,
            number: c.attempts,
        })
    }

    pub fn finish(&mut self, attempt: &Attempt, outcome: Outcome) -> Result<(), Error> {
        if !Arc::ptr_eq(&self.scope, &attempt.scope) {
            return Err(Error::StaleAttempt);
        }
        let c = self.capture_mut(attempt.bookmark, attempt.format)?;
        if c.attempts != attempt.number || c.state != FormatState::Running {
            return Err(Error::StaleAttempt);
        }
        c.state = match outcome {
            Outcome::ReportedComplete => FormatState::ReportedComplete,
            Outcome::Failed(reason) => FormatState::Failed(reason),
        };
        Ok(())
    }

    pub fn retry(&mut self, id: BookmarkId, format: Format) -> Result<(), Error> {
        let c = self.capture_mut(id, format)?;
        if !matches!(c.state, FormatState::Failed(_)) {
            return Err(Error::InvalidTransition);
        }
        if c.attempts >= MAX_ATTEMPTS {
            return Err(Error::Limit);
        }
        c.state = FormatState::Queued;
        Ok(())
    }

    fn capture_mut(&mut self, id: BookmarkId, format: Format) -> Result<&mut Capture, Error> {
        self.records
            .get_mut(&id)
            .and_then(|b| b.captures.get_mut(&format))
            .ok_or(Error::Missing)
    }
}
