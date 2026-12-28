//! Offline copy of a standalone directory. Keep the same lease as serve for
//! the full copy, and publish only after the last file has been written.
use super::output::Output;
use anyhow::{Context, Result, ensure};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let dest = to.join(&name);
        let meta = entry.metadata()?;
        if meta.is_dir() {
            fs::create_dir(&dest)?;
            copy_tree(&entry.path(), &dest)?;
        } else {
            ensure!(
                meta.is_file() && meta.nlink() == 1,
                "Refusing linked or special file {:?}",
                entry.path()
            );
            fs::copy(entry.path(), &dest)?;
            fs::File::open(&dest)?.sync_all()?;
        }
    }
    fs::File::open(to)?.sync_all()?;
    Ok(())
}

pub(super) fn snapshot(source: &Path, target: &Path, output: Output) -> Result<()> {
    let source = source.canonicalize()?;
    ensure!(
        source.join("serve.lock").is_file() && source.join("store").is_dir(),
        "Expected a stopped local agentd data directory with a store"
    );
    let _lease = crate::serve::data_lease(&source)?;
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    ensure!(
        !parent.starts_with(&source),
        "Destination is inside the source directory"
    );
    ensure!(!target.try_exists()?, "Choose a new destination");
    let temp = tempfile::Builder::new()
        .prefix(".agentd-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(&parent)?;
    copy_tree(&source, temp.path()).context("Copying standalone data")?;
    fs::rename(temp.path(), target)?;
    fs::File::open(parent)?.sync_all()?;
    if output.is_text() {
        println!("Copied local data to {}", target.display());
    } else {
        output.print(&serde_json::json!({"directory":target}));
    }
    Ok(())
}
