//! Shared existing wire-safe text projection; no content is interpreted.

/// Bound the wire explanation independently of provider output. The complete
/// reason stays in the attempt's local evidence, including any NUL scalars.
pub(crate) const MAX_FAILURE_REASON_BYTES: usize = 16 * 1024;

pub(crate) fn storable_failure_reason(reason: &str) -> String {
    const TRUNCATED: &str = " [truncated; full reason in node journal]";
    let mut bounded = String::new();
    for ch in reason.chars() {
        let ch = if ch == '\0' { '\u{FFFD}' } else { ch };
        if bounded.len() + ch.len_utf8() > MAX_FAILURE_REASON_BYTES - TRUNCATED.len() {
            bounded.push_str(TRUNCATED);
            return bounded;
        }
        bounded.push(ch);
    }
    bounded
}

/// A result's content as the platform can store it, and how many characters
/// had to change (`SIGNOFF-REPAIR.4.4.10.3`).
///
/// Provider output passes through verbatim with ONE exception: U+0000. No store
/// in the platform can hold it (PostgreSQL refuses it in `jsonb` and in `text`),
/// so the verbatim bytes could only ever be refused, and the whole paid result
/// lost for one character. Each NUL becomes U+FFFD, the Unicode replacement
/// character, which is visible where the NUL stood, and the result states
/// EXACTLY where (`SIGNOFF-REPAIR.4.4.10.3.1`): canonical maximal runs
/// `[start, len]` over Unicode scalar indices into the returned content. A
/// U+FFFD the provider itself emitted is not in a run, so the replacement is
/// lossless: the original is the content with the run scalars set back to
/// U+0000. Every other character, control characters included, is untouched.
pub(crate) fn storable_content(chunks: &[String]) -> (String, Vec<[usize; 2]>) {
    let mut content = String::new();
    let mut runs: Vec<[usize; 2]> = Vec::new();
    for (at, c) in chunks.iter().flat_map(|chunk| chunk.chars()).enumerate() {
        if c == '\0' {
            match runs.last_mut() {
                Some([start, len]) if *start + *len == at => *len += 1,
                _ => runs.push([at, 1]),
            }
            content.push('\u{FFFD}');
        } else {
            content.push(c);
        }
    }
    (content, runs)
}
