//! Shared sibling-worker discovery for deployments and Cargo test executables.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub(crate) fn sibling_binary(name: &str) -> PathBuf {
    let build = std::env::var_os("CARGO_BUILD_BUILD_DIR").map(PathBuf::from);
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    std::env::current_exe()
        .ok()
        .and_then(|exe| directory_for_exe(&exe, build.as_deref(), target.as_deref()))
        .map(|directory| directory.join(name))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn directory_for_exe(
    executable: &Path,
    build: Option<&Path>,
    target: Option<&Path>,
) -> Option<PathBuf> {
    let directory = executable.parent()?;
    // The published server keeps adjacent workers even in a directory named deps.
    if directory.ends_with("deps") && executable.file_stem() != Some(OsStr::new("rb-server")) {
        build
            .zip(target)
            .and_then(|(build, target)| {
                let profile = directory.strip_prefix(build).ok()?.parent()?;
                Some(target.join(profile))
            })
            .or_else(|| directory.parent().map(Path::to_path_buf))
    } else {
        Some(directory.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deployed_binary_keeps_adjacent_workers_with_cargo_environment() {
        assert_eq!(
            directory_for_exe(
                Path::new("checkout/target/release/rb-server"),
                Some(Path::new("checkout/cache")),
                Some(Path::new("checkout/target")),
            ),
            Some(PathBuf::from("checkout/target/release"))
        );
    }

    #[test]
    fn deployed_server_in_directory_named_deps_keeps_adjacent_workers() {
        for executable in ["deployment/deps/rb-server", "deployment/deps/rb-server.exe"] {
            assert_eq!(
                directory_for_exe(Path::new(executable), None, None),
                Some(PathBuf::from("deployment/deps"))
            );
        }
    }

    #[test]
    fn legacy_test_executable_keeps_profile_directory() {
        assert_eq!(
            directory_for_exe(
                Path::new("checkout/target/debug/deps/server-test"),
                None,
                None
            ),
            Some(PathBuf::from("checkout/target/debug"))
        );
    }

    #[test]
    fn separate_intermediates_resolve_to_final_artifacts() {
        assert_eq!(
            directory_for_exe(
                Path::new("checkout/cache/debug/deps/server-test"),
                Some(Path::new("checkout/cache")),
                Some(Path::new("checkout/target")),
            ),
            Some(PathBuf::from("checkout/target/debug"))
        );
    }

    #[test]
    fn target_triple_and_release_profile_are_preserved() {
        assert_eq!(
            directory_for_exe(
                Path::new("checkout/cache/aarch64-unknown-linux-gnu/release/deps/server-test"),
                Some(Path::new("checkout/cache")),
                Some(Path::new("checkout/target")),
            ),
            Some(PathBuf::from(
                "checkout/target/aarch64-unknown-linux-gnu/release"
            ))
        );
    }

    #[test]
    fn custom_profile_is_preserved() {
        assert_eq!(
            directory_for_exe(
                Path::new("checkout/cache/preview/deps/server-test"),
                Some(Path::new("checkout/cache")),
                Some(Path::new("checkout/target")),
            ),
            Some(PathBuf::from("checkout/target/preview"))
        );
    }

    #[test]
    fn unrelated_directory_prefix_keeps_legacy_fallback() {
        assert_eq!(
            directory_for_exe(
                Path::new("checkout/cache-other/debug/deps/server-test"),
                Some(Path::new("checkout/cache")),
                Some(Path::new("checkout/target")),
            ),
            Some(PathBuf::from("checkout/cache-other/debug"))
        );
    }

    #[test]
    fn partial_cargo_configuration_keeps_legacy_fallback() {
        for (build, target) in [
            (Some(Path::new("checkout/cache")), None),
            (None, Some(Path::new("checkout/target"))),
        ] {
            assert_eq!(
                directory_for_exe(
                    Path::new("checkout/cache/debug/deps/server-test"),
                    build,
                    target
                ),
                Some(PathBuf::from("checkout/cache/debug"))
            );
        }
    }

    #[test]
    fn current_program_can_select_both_sibling_names() {
        let extraction = sibling_binary("reasonbraid-extract");
        let browse = sibling_binary("reasonbraid-browse");
        assert_eq!(extraction.file_name().unwrap(), "reasonbraid-extract");
        assert_eq!(browse.file_name().unwrap(), "reasonbraid-browse");
        assert_eq!(extraction.parent(), browse.parent());
        assert!(!extraction.parent().unwrap().as_os_str().is_empty());
    }
}
