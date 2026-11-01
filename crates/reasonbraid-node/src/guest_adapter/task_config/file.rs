//! Task-specific bound around the shared protected operator DATA reader.
pub(super) fn read(relative: &str) -> std::io::Result<Vec<u8>> {
    crate::configuration_file::read(relative, super::MAX_TASK_WORKER_CONFIG_BYTES)
}
