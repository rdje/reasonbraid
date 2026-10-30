//! Canonical names for repository-relative operator preparation data.
use std::io;

pub(crate) fn relative(value: &str) -> io::Result<()> {
    let refused = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    if value.is_empty() || value.len() > 1024 || value.split('/').count() > 16 {
        return Err(refused("bounded relative preparation path required"));
    }
    for part in value.split('/') {
        if part.is_empty()
            || part.len() > 255
            || matches!(part, "." | ".." | ".git")
            || !part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
        {
            return Err(refused("canonical relative preparation path required"));
        }
    }
    Ok(())
}
