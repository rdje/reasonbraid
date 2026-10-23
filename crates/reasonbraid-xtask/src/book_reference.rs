//! Publish a complete rustdoc tree behind the book's source-owned API route.

use crate::api_reference::{check_entry, check_tree, checked_directory, create_file, device};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const BOOK: &str = "docs/book/book";
const MARKER: &str = "reasonbraid-api-owner.txt";
const OWNER: &[u8] = b"reasonbraid-api-publication-v1\n";

fn owned_publication(root_device: u64, path: &Path) -> Result<(), String> {
    check_tree(root_device, path)?;
    let marker = path.join(MARKER);
    check_entry(root_device, &marker, false)?;
    if fs::read(marker).map_err(|error| format!("read API publication owner: {error}"))? != OWNER {
        return Err("refusing API publication with an unknown owner marker".to_owned());
    }
    Ok(())
}

fn prepare_book(root: &Path, root_device: u64) -> Result<PathBuf, String> {
    let book = checked_directory(root, Path::new(BOOK))?;
    // The renderer can rewrite this whole output, so check it before dispatch.
    check_tree(root_device, &book)?;
    let api = book.join("api");
    match fs::symlink_metadata(&api) {
        Ok(_) => {
            owned_publication(root_device, &api)?;
            fs::remove_dir_all(&api)
                .map_err(|error| format!("remove owned API publication: {error}"))?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("inspect previous API publication: {error}")),
    }
    Ok(book)
}

fn copy_contents(source: &Path, destination: &Path, top: bool) -> Result<(), String> {
    for entry in fs::read_dir(source).map_err(|error| format!("read API assets: {error}"))? {
        let entry = entry.map_err(|error| format!("read API asset entry: {error}"))?;
        let name = entry.file_name();
        if top && name == "index.html" {
            continue;
        }
        if top && name == MARKER {
            return Err("API assets collide with the publication owner marker".to_owned());
        }
        let from = entry.path();
        let to = destination.join(name);
        let metadata =
            fs::symlink_metadata(&from).map_err(|error| format!("inspect API asset: {error}"))?;
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            fs::create_dir(&to).map_err(|error| format!("create API asset directory: {error}"))?;
            copy_contents(&from, &to, false)?;
        } else if metadata.is_file() && !metadata.file_type().is_symlink() {
            let mut input =
                File::open(&from).map_err(|error| format!("open API asset: {error}"))?;
            let mut output = create_file(&to)
                .map_err(|error| format!("create API asset without overwriting: {error}"))?;
            io::copy(&mut input, &mut output)
                .map_err(|error| format!("copy API asset: {error}"))?;
        } else {
            return Err("refusing an unexpected API asset type".to_owned());
        }
    }
    Ok(())
}

fn publish(root: &Path, source: &Path) -> Result<ExitCode, String> {
    let root_device = device(&fs::metadata(root).map_err(|error| format!("repository: {error}"))?)?;
    check_tree(root_device, source)?;
    let index = fs::read_to_string(source.join("index.html"))
        .map_err(|error| format!("read derived API index: {error}"))?;
    let body = index
        .strip_suffix("</html>\n")
        .ok_or_else(|| "unexpected derived API index format".to_owned())?;
    let linked = format!("{body}<p><a href=\"../index.html\">ReasonBraid book</a></p>\n</html>\n");
    let book = prepare_book(root, root_device)?;
    let code = crate::build_book(root)?;
    if code != ExitCode::SUCCESS {
        return Ok(code);
    }
    check_tree(root_device, &book)?;
    check_entry(root_device, &book.join("index.html"), false)?;
    let api = book.join("api");
    owned_publication(root_device, &api)?;
    check_entry(root_device, &api.join("index.html"), false)?;
    // The renderer's honest landing stays visible until every asset has copied.
    copy_contents(source, &api, true)?;
    check_tree(root_device, &api)?;
    let code = crate::check_reference(root, "--check-book")?;
    if code != ExitCode::SUCCESS {
        return Ok(code);
    }
    let temporary = api.join(".reasonbraid-linked-index.tmp");
    let mut output =
        create_file(&temporary).map_err(|error| format!("create linked API index: {error}"))?;
    output
        .write_all(linked.as_bytes())
        .and_then(|()| output.sync_all())
        .map_err(|error| format!("write linked API index: {error}"))?;
    fs::rename(&temporary, api.join("index.html"))
        .map_err(|error| format!("publish linked API index: {error}"))?;
    println!("Documentation artifact: {BOOK}/index.html (API: api/index.html)");
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn build(root: &Path) -> Result<ExitCode, String> {
    crate::api_reference::with_generated(root, |source| publish(root, source))
}
