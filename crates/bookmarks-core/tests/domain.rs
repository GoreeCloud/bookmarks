use bookmarks_core::*;

fn add(lib: &mut Library, url: &str) -> BookmarkId {
    match lib.save(url, "Example").unwrap() {
        SaveResult::Created(id) => id,
        _ => panic!("expected new bookmark"),
    }
}

#[test]
fn normalize_authority_only() {
    let x = SavedUrl::parse("HTTPS://EXAMPLE.ORG:443/a%2Fb?x=1&x=2#part").unwrap();
    assert_eq!(x.original(), "HTTPS://EXAMPLE.ORG:443/a%2Fb?x=1&x=2#part");
    assert_eq!(x.canonical(), "https://example.org/a%2Fb?x=1&x=2#part");
}
#[test]
fn credentials_and_ambiguous_urls_rejected() {
    for raw in [
        "javascript:alert(1)",
        "file:///tmp/a",
        "https://user:secret@example.org",
        "https://@example.org",
        "https:///example.org",
        "https://example.org\\x",
        "https://exam\nple.org",
        " https://example.org",
        "https://example.org/a b",
        "https://",
        "https://example.org:99999",
        "//example.org",
    ] {
        assert!(
            matches!(SavedUrl::parse(raw), Err(Error::InvalidUrl)),
            "{raw}"
        );
    }
}
#[test]
fn identity_preserves_query_order_fragments_and_paths() {
    let mut lib = Library::default();
    for raw in [
        "https://example.org/a?x=1&y=2",
        "https://example.org/a?y=2&x=1",
        "https://example.org/a?x=1&y=2#z",
        "https://example.org/a/../a?x=1&y=2",
        "https://example.org/a%2F",
        "https://example.org/a/",
    ] {
        add(&mut lib, raw);
    }
    assert_eq!(lib.len(), 6);
}
#[test]
fn duplicate_does_not_overwrite() {
    let mut lib = Library::default();
    let id = add(&mut lib, "https://example.org");
    lib.request_capture(id, &[Format::Html]).unwrap();
    assert_eq!(
        lib.save("HTTPS://EXAMPLE.ORG:443/", "Other").unwrap(),
        SaveResult::Existing(id)
    );
    assert_eq!(lib.get(id).unwrap().title(), "Example");
    assert_eq!(
        lib.get(id).unwrap().format_state(Format::Html),
        Some(FormatState::Queued)
    );
    assert_eq!(lib.len(), 1);
}
#[test]
fn invalid_data_is_atomic() {
    let mut lib = Library::default();
    assert_eq!(
        lib.save("https://example.org", " "),
        Err(Error::InvalidTitle)
    );
    assert!(lib.is_empty());
    assert_eq!(
        lib.save("https://example.org", &"x".repeat(513)),
        Err(Error::InvalidTitle)
    );
    assert!(lib.is_empty());
}
#[test]
fn optimistic_rename_and_noop() {
    let mut lib = Library::default();
    let id = add(&mut lib, "https://example.org");
    assert_eq!(lib.rename(id, 1, "Example"), Ok(1));
    assert_eq!(lib.rename(id, 1, "Changed"), Ok(2));
    assert_eq!(lib.rename(id, 1, "Stale"), Err(Error::Conflict));
    assert_eq!(lib.get(id).unwrap().title(), "Changed");
}
#[test]
fn failure_preserves_bookmark_and_reports_partial() {
    let mut lib = Library::default();
    let id = add(&mut lib, "https://example.org");
    assert_eq!(lib.get(id).unwrap().capture_status(), None);
    lib.request_capture(id, &[Format::Html, Format::Pdf])
        .unwrap();
    assert_eq!(
        lib.get(id).unwrap().capture_status(),
        Some(CaptureStatus::Queued)
    );
    let html = lib.start(id, Format::Html).unwrap();
    assert_eq!(
        lib.get(id).unwrap().capture_status(),
        Some(CaptureStatus::Processing)
    );
    lib.finish(&html, Outcome::ReportedComplete).unwrap();
    let pdf = lib.start(id, Format::Pdf).unwrap();
    lib.finish(&pdf, Outcome::Failed(Failure::Timeout)).unwrap();
    assert_eq!(
        lib.get(id).unwrap().capture_status(),
        Some(CaptureStatus::Partial)
    );
    assert_eq!(lib.len(), 1);
}
#[test]
fn retry_rejects_stale_worker_and_leaves_other_format() {
    let mut lib = Library::default();
    let id = add(&mut lib, "https://example.org");
    lib.request_capture(id, &[Format::Html, Format::Pdf])
        .unwrap();
    let html = lib.start(id, Format::Html).unwrap();
    lib.finish(&html, Outcome::ReportedComplete).unwrap();
    let old = lib.start(id, Format::Pdf).unwrap();
    lib.finish(&old, Outcome::Failed(Failure::Interrupted))
        .unwrap();
    lib.retry(id, Format::Pdf).unwrap();
    let new = lib.start(id, Format::Pdf).unwrap();
    assert_eq!(
        lib.finish(&old, Outcome::ReportedComplete),
        Err(Error::StaleAttempt)
    );
    lib.finish(&new, Outcome::ReportedComplete).unwrap();
    assert_eq!(
        lib.get(id).unwrap().capture_status(),
        Some(CaptureStatus::ReportedComplete)
    );
    assert_eq!(lib.retry(id, Format::Html), Err(Error::InvalidTransition));
}
#[test]
fn bounded_attempts_and_idempotent_request() {
    let mut lib = Library::default();
    let id = add(&mut lib, "https://example.org");
    lib.request_capture(id, &[Format::Warc]).unwrap();
    for n in 0..3 {
        let a = lib.start(id, Format::Warc).unwrap();
        assert!(matches!(
            lib.start(id, Format::Warc),
            Err(Error::InvalidTransition)
        ));
        lib.finish(&a, Outcome::Failed(Failure::ResourceLimit))
            .unwrap();
        assert_eq!(
            lib.finish(&a, Outcome::ReportedComplete),
            Err(Error::StaleAttempt)
        );
        if n < 2 {
            lib.retry(id, Format::Warc).unwrap();
        }
    }
    lib.request_capture(id, &[Format::Warc]).unwrap();
    assert_eq!(lib.retry(id, Format::Warc), Err(Error::Limit));
    assert_eq!(
        lib.get(id).unwrap().capture_status(),
        Some(CaptureStatus::Failed)
    );
}
#[test]
fn local_libraries_do_not_share_data() {
    let mut a = Library::default();
    let b = Library::default();
    let id = add(&mut a, "https://example.org");
    assert!(b.get(id).is_none());
}
#[test]
fn invalid_capture_request_does_not_mutate() {
    let mut lib = Library::default();
    let id = add(&mut lib, "https://example.org");
    assert_eq!(lib.request_capture(id, &[]), Err(Error::Limit));
    assert_eq!(lib.get(id).unwrap().capture_status(), None);
    assert!(matches!(lib.start(id, Format::Html), Err(Error::Missing)));
}
#[test]
fn limits_and_ip_literal_behavior() {
    assert!(matches!(
        SavedUrl::parse(&format!("https://example.org/{}", "a".repeat(8192))),
        Err(Error::InvalidUrl)
    ));
    // Storing an IP literal is not a permission to fetch it.
    assert_eq!(
        SavedUrl::parse("http://[::1]:8080/").unwrap().canonical(),
        "http://[::1]:8080/"
    );
}

#[test]
fn attempt_from_other_library_cannot_complete_local_job() {
    let mut a = Library::default();
    let mut b = Library::default();
    let a_id = add(&mut a, "https://example.org/a");
    let b_id = add(&mut b, "https://example.org/b");
    a.request_capture(a_id, &[Format::Html]).unwrap();
    b.request_capture(b_id, &[Format::Html]).unwrap();
    let a_attempt = a.start(a_id, Format::Html).unwrap();
    let b_attempt = b.start(b_id, Format::Html).unwrap();
    assert_eq!(
        b.finish(&a_attempt, Outcome::ReportedComplete),
        Err(Error::StaleAttempt)
    );
    assert_eq!(
        b.get(b_id).unwrap().format_state(Format::Html),
        Some(FormatState::Running)
    );
    b.finish(&b_attempt, Outcome::ReportedComplete).unwrap();
}

#[test]
fn distinct_hosts_and_ports_remain_distinct() {
    let mut lib = Library::default();
    for raw in [
        "http://example.org/",
        "https://example.org/",
        "https://example.org:444/",
        "https://other.example.org/",
        "https://example.org./",
    ] {
        add(&mut lib, raw);
    }
    assert_eq!(lib.len(), 5);
}
