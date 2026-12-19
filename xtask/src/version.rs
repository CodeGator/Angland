//! Reading and changing the version, which lives in one place: `[workspace.package]`.

use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The version in the root `Cargo.toml`.
pub(crate) fn get(root: &Path) -> Result<String> {
    let text = std::fs::read_to_string(root.join("Cargo.toml"))?;
    let (_, rest) = package_section(&text)?;
    version_line(rest)
        .map(|(_, v)| v.to_owned())
        .ok_or_else(|| "no version in [workspace.package]".into())
}

/// Changes the version in `Cargo.toml`, then lets cargo bring `Cargo.lock` in step.
pub(crate) fn set(root: &Path, new: &str) -> Result<()> {
    let valid = new.split('.').count() == 3
        && new
            .split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if !valid {
        return Err(format!("\"{new}\" is not a version like 0.2.0").into());
    }
    let path = root.join("Cargo.toml");
    let text = std::fs::read_to_string(&path)?;
    let (start, rest) = package_section(&text)?;
    let (offset, old) = version_line(rest).ok_or("no version in [workspace.package]")?;
    let at = start + offset;
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..at]);
    out.push_str(new);
    out.push_str(&text[at + old.len()..]);
    std::fs::write(&path, out)?;

    // Any command that reads the workspace rewrites the lock file's versions.
    let status = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .stdout(std::process::Stdio::null())
        .status()?;
    if !status.success() {
        return Err("cargo metadata failed, so Cargo.lock was not updated".into());
    }
    println!("{old} -> {new}");
    Ok(())
}

/// Where `[workspace.package]` begins, and the text from there to the next section.
fn package_section(text: &str) -> Result<(usize, &str)> {
    let start = text
        .find("[workspace.package]")
        .ok_or("no [workspace.package] in Cargo.toml")?;
    let body = &text[start..];
    let end = body[1..].find("\n[").map_or(body.len(), |i| i + 1);
    Ok((start, &body[..end]))
}

/// The offset and text of the quoted version in a section.
fn version_line(section: &str) -> Option<(usize, &str)> {
    let line_start = section
        .match_indices("version")
        .map(|(i, _)| i)
        .find(|&i| i == 0 || section.as_bytes()[i - 1] == b'\n')?;
    let open = line_start + section[line_start..].find('"')? + 1;
    let close = open + section[open..].find('"')?;
    Some((open, &section[open..close]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace.dependencies]\nversion = \"9\"\n";

    #[test]
    fn finds_the_workspace_version_only() {
        let (start, rest) = package_section(SAMPLE).unwrap();
        let (offset, v) = version_line(rest).unwrap();
        assert_eq!(v, "0.1.0");
        assert_eq!(&SAMPLE[start + offset..start + offset + 5], "0.1.0");
    }
}
