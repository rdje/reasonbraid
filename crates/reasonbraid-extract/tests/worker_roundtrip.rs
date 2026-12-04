//! The worker's stdio contract (PHASE-4.4.2): spawn the BUILT binary, send
//! ONE request line on stdin, read ONE response line from stdout, assert the
//! Derivation shape — the process boundary is the quarantine.

mod support;

use std::io::Write;
use std::process::{Command, Stdio};

fn run_atom_worker(bytes: &[u8]) -> serde_json::Value {
    let input = support::Input::new(bytes);
    let request = serde_json::json!({
        "input_path": input.path().display().to_string(),
        "media_type": "application/atom+xml",
        "limits": {
            "max_input_bytes": 1048576,
            "max_output_bytes": 1048576,
            "max_chunks": 64,
            "max_entry_bytes": 1048576,
            "max_decompression_ratio": 10.0
        }
    });

    let mut child = Command::new(env!("CARGO_BIN_EXE_reasonbraid-extract"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the worker spawns");
    let mut stdin = child.stdin.take().expect("the worker stdin");
    writeln!(stdin, "{request}").expect("the request writes");
    drop(stdin);
    let output = child.wait_with_output().expect("the worker exits");
    assert!(output.status.success(), "worker exit: {}", output.status);
    serde_json::from_slice(&output.stdout).expect("the response is JSON")
}

#[test]
fn the_worker_stdio_roundtrip_derives_the_chunks() {
    let feed = br#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Roundtrip Feed</title>
  <entry><title>One</title><summary>the first</summary></entry>
</feed>"#;
    let response = run_atom_worker(feed);
    assert!(response["parent_digest"]
        .as_str()
        .unwrap()
        .starts_with("sha256:"));
    assert_eq!(response["extractor_version"], "0.1.0");
    let chunks = response["chunks"].as_array().expect("the chunks");
    let joined: String = chunks
        .iter()
        .map(|c| c["text"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("|");
    assert!(joined.contains("Roundtrip Feed"), "{joined}");
    assert!(joined.contains("One"), "{joined}");
    assert!(joined.contains("the first"), "{joined}");
    for chunk in chunks {
        assert!(
            chunk["digest"].as_str().unwrap().starts_with("sha256:"),
            "every chunk carries its digest"
        );
    }
}

#[test]
fn the_worker_stdio_roundtrip_returns_the_named_refusal() {
    let response = run_atom_worker(b"not a feed");
    assert_eq!(response["error"]["kind"], "feed_unreadable", "{response}");
    assert!(
        response["error"]["message"]
            .as_str()
            .unwrap()
            .contains("feed"),
        "{response}"
    );
}

#[test]
fn the_atom_worker_preserves_ordered_rich_content_and_legacy_dates() {
    let feed = br#"<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Parts &amp; Tools</title><subtitle type="html">&lt;b&gt;Catalog&lt;/b&gt;</subtitle>
  <updated>Fri, 12 Feb 2016 14:08:24 +0000</updated>
  <entry><title>First</title><summary><![CDATA[One <item>]]></summary>
    <content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><b>Size &amp; style</b><br /></div></content>
  </entry>
  <entry><title>Remote content</title><published>2016-02-12</published>
    <content src="https://example.com/content"/>
  </entry>
</feed>"#;
    let response = run_atom_worker(feed);
    let chunks = response["chunks"].as_array().expect("the chunks");
    let texts: Vec<_> = chunks
        .iter()
        .map(|chunk| chunk["text"].as_str().expect("chunk text"))
        .collect();
    assert_eq!(
        texts,
        [
            "Parts & Tools\n<b>Catalog</b>",
            concat!(
                "First\nOne <item>\n",
                r#"<div xmlns="http://www.w3.org/1999/xhtml"><b>Size &amp; style</b><br /></div>"#,
            ),
            "Remote content",
        ]
    );
}

#[test]
fn the_atom_worker_decodes_latin_1_text() {
    let feed = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\
        <feed><title>Caf\xe9</title><entry><title>Cr\xe8me</title></entry></feed>";
    let response = run_atom_worker(feed);
    assert_eq!(response["chunks"][0]["text"], "Café");
    assert_eq!(response["chunks"][1]["text"], "Crème");
}

#[test]
fn the_atom_worker_refuses_invalid_dates_and_text_types() {
    let bad_date = br#"<feed><title>Catalog</title><entry><title>One</title>
        <published>Yesterday</published></entry></feed>"#;
    let bad_weekday = br#"<feed><title>Catalog</title>
        <updated>Sat, 12 Feb 2016 14:08:24 +0000</updated></feed>"#;
    let bad_text = br#"<feed><title type="application/json">Catalog</title></feed>"#;
    for (feed, detail) in [
        (bad_date.as_slice(), "Yesterday"),
        (bad_weekday.as_slice(), "Sat, 12 Feb 2016"),
        (bad_text.as_slice(), "application/json"),
    ] {
        let response = run_atom_worker(feed);
        assert_eq!(response["error"]["kind"], "feed_unreadable", "{response}");
        assert!(
            response["error"]["message"]
                .as_str()
                .expect("refusal message")
                .contains(detail),
            "{response}"
        );
    }
}
