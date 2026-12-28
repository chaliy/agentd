//! Keep the controller identity stable while a client migrates to a new key.
use super::output::Output;
use anyhow::{Result, ensure};
use std::fs;
use std::io::{IsTerminal, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

fn rotated(original: &str, id: &str, key: &str, retire: bool) -> Result<String> {
    ensure!(crate::install::valid_name(id), "Invalid key ID");
    ensure!(
        key.len() >= 24 && !key.contains([',', '\n', '\r']) && key.trim() == key,
        "Expected one secret of at least 24 characters"
    );
    let mut found = false;
    let mut staged = false;
    let mut lines = Vec::new();
    for line in original.split([',', '\n']) {
        if let Some((owner, value)) = line.trim().split_once(':')
            && !owner.starts_with('#')
        {
            ensure!(
                value != key || owner == id,
                "Secret already in use by a different identity"
            );
            if owner == id {
                found = true;
                staged |= value == key;
                if retire {
                    continue;
                }
            }
        }
        lines.push(line);
    }
    ensure!(found, "Unknown API key ID");
    ensure!(
        !retire || staged,
        "Stage and verify this secret before retiring old keys"
    );
    let mut next = lines.join("\n");
    if retire || !staged {
        if !next.is_empty() && !next.ends_with('\n') {
            next.push('\n');
        }
        next.push_str(&format!("{id}:{key}\n"));
    }
    crate::install_auth::Auth::default().with_keys(&next)?;
    Ok(next)
}

pub(super) fn rotate(file: &Path, id: &str, retire: bool, output: Output) -> Result<()> {
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = fs::File::open(parent)?;
    dir.try_lock()?;
    let original = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(file)?;
    let meta = original.metadata()?;
    ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.mode() & 0o077 == 0,
        "Use a private regular key file with mode 0600"
    );
    ensure!(
        !std::io::stdin().is_terminal(),
        "Pipe the new secret on standard input"
    );
    let input = std::io::read_to_string(std::io::stdin())?;
    let next = rotated(
        &std::io::read_to_string(original)?,
        id,
        input.trim_end_matches(['\r', '\n']),
        retire,
    )?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    ensure!(
        tmp.as_file().metadata()?.uid() == meta.uid(),
        "Run as the key file owner"
    );
    tmp.write_all(next.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(file)?;
    dir.sync_all()?;
    super::manage::done(
        output,
        id,
        if retire { "retired old keys" } else { "staged" },
    );
    Ok(())
}

#[test]
fn retire_only_a_previously_staged_key() {
    let old = "app:0123456789abcdefghijklmnop\nother:abcdefghijklmnopqrstuvwxyz\n";
    let key = "abcdefghijklmnopqrstuvwx";
    assert!(rotated(old, "app", key, true).is_err());
    assert!(rotated(old, "app", &format!("{key},evil:{key}"), false).is_err());
    let both = rotated(old, "app", key, false).unwrap();
    assert!(both.contains(old));
    let next = rotated(&both, "app", key, true).unwrap();
    assert!(next.contains("other:") && next.contains(key) && !next.contains("012345"));
}
