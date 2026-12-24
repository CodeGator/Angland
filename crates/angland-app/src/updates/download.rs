//! Downloading a release's installer and checking it against the release's
//! checksum file. Both come over HTTPS from this repository's releases, and
//! GitHub's redirects are followed only to where it keeps release files.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

use super::Problem;

/// Where this repository's release files are, less the tag and the name.
pub(crate) const RELEASES: &str = "https://github.com/CodeGator/Angland/releases/download/";
/// The servers GitHub redirects a release file's request to.
const FILE_SERVERS: [&str; 2] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
/// The release file that lists the others' SHA-256.
const CHECKSUMS: &str = "SHA256SUMS.txt";
/// The release file that holds the maintainer's signature on [`CHECKSUMS`], made with minisign.
const SIGNATURE: &str = "SHA256SUMS.txt.minisig";
/// The key a release's checksum file has to be signed with: the public half of the maintainer's own
/// key, which is not kept anywhere GitHub can reach. Until `tools/sign-release.ps1 -Init` has put
/// the real one there it is a placeholder, which trusts nothing.
const UPDATE_KEY: &str = include_str!("update-key.pub");
/// The longest checksum file that is read (bytes).
const MOST_CHECKSUMS: u64 = 64 << 10;
/// The longest signature that is read (bytes). minisign's default key is SLH-DSA, whose signatures
/// are about 10 KB as text.
const MOST_SIGNATURE: u64 = 32 << 10;
/// The largest installer that is taken (bytes).
const MOST_INSTALLER: u64 = 200 << 20;
/// The longest one file may take to arrive.
const PATIENCE: Duration = Duration::from_secs(15 * 60);
/// What the folders made for updates are called, in the temporary files.
pub(super) const FOLDER: &str = "angland-update-";

/// An installer that has arrived and matches its checksum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ready {
    pub version: String,
    /// A folder made for this update, which holds the installer.
    pub folder: PathBuf,
    pub installer: PathBuf,
    /// Lower-case hexadecimal.
    pub sha256: String,
}

/// A download under way, away from the screen.
pub(super) struct Download {
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    pub(super) result: Receiver<Result<Ready, Problem>>,
}

impl Download {
    /// Fetch the installer of `version` from under `releases`.
    pub(super) fn start(
        ctx: &egui::Context,
        releases: &str,
        strict: bool,
        version: &str,
    ) -> Download {
        let done = Arc::new(AtomicU64::new(0));
        let total = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (sender, result) = channel();
        let from = From {
            releases: releases.to_string(),
            strict,
            key: key_for(strict),
        };
        let (version, repaint) = (version.to_string(), ctx.clone());
        let progress = Progress {
            done: done.clone(),
            total: total.clone(),
            cancel: cancel.clone(),
        };
        std::thread::spawn(move || {
            let got = fetch(&from, &version, &progress);
            // No one is waiting for one that was cancelled.
            if let Err(unwanted) = sender.send(got)
                && let Ok(ready) = unwanted.0
            {
                discard(&ready.folder);
            }
            repaint.request_repaint();
        });
        Download {
            done,
            total,
            cancel,
            result,
        }
    }

    /// Bytes of the installer that have arrived, and how many there are (0
    /// until known).
    pub(super) fn progress(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
}

impl Drop for Download {
    /// A download no one is looking at is stopped.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

struct From {
    releases: String,
    /// HTTPS and the allowed servers only. Tests ask a stand-in on this
    /// computer without it.
    strict: bool,
    /// The public key (as minisign's file has it) the checksum file's signature has to be made with.
    /// Tests ask a stand-in on this computer, which has none.
    key: Option<String>,
}

#[derive(Default)]
struct Progress {
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}

/// The key a download is checked against: the one built in, unless `strict` is off, which only
/// tests' stand-in servers do.
fn key_for(strict: bool) -> Option<String> {
    strict.then(|| UPDATE_KEY.to_string())
}

/// The name of a release's installer.
fn installer_name(version: &str) -> String {
    format!("Angland-{version}-x64.msi")
}

/// Whether `url` is one of this repository's release files, or a place GitHub
/// sends a request for one.
fn allowed(url: &str) -> bool {
    if url.starts_with(RELEASES) {
        // Nothing that climbs out of the releases.
        let path = url.split(['?', '#']).next().unwrap_or_default();
        return !path.contains("..") && !path.contains('%') && !path.contains('\\');
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let server = rest.split(['/', '?', '#']).next().unwrap_or_default();
    FILE_SERVERS.contains(&server)
}

/// Ask for `url`, following redirects one at a time so each can be checked.
fn open(from: &From, url: String) -> Result<ureq::http::Response<ureq::Body>, Problem> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .https_only(from.strict)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(PATIENCE))
        .build()
        .into();
    let mut url = url;
    for _ in 0..5 {
        if from.strict && !allowed(&url) {
            return Err(Problem::with(
                "The download led away from Angland's releases, so it was stopped.",
                url,
            ));
        }
        let reply = agent
            .get(&url)
            .header("user-agent", "Angland")
            .call()
            .map_err(|e| Problem::with("The download could not be started.", e))?;
        match reply.status().as_u16() {
            200 => return Ok(reply),
            301 | 302 | 303 | 307 | 308 => {
                url = reply
                    .headers()
                    .get("location")
                    .and_then(|l| l.to_str().ok())
                    .ok_or_else(|| Problem::new("GitHub redirected the download nowhere."))?
                    .to_string();
            }
            404 => return Err(Problem::with("The release is missing a file.", url)),
            code => return Err(Problem::new(format!("GitHub answered with error {code}."))),
        }
    }
    Err(Problem::new("GitHub redirected the download too often."))
}

/// The checksum `sums` gives for the file called `name`, in the format of
/// `sha256sum`.
fn checksum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, file) = line.trim_end().split_once(' ')?;
        let file = file.strip_prefix([' ', '*']).unwrap_or(file);
        let hex = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
        (file == name && hex).then(|| sum.to_ascii_lowercase())
    })
}

/// Checks that `signature` (the text of a `.minisig` file) is the owner of `key`'s signature on
/// `sums`, so that the checksums, and the installer they vouch for, are what the owner released.
/// Only current signatures count, not the old format that did not cover a file's name.
fn verify_sums(key: &str, sums: &str, signature: &str) -> Result<(), Problem> {
    if key.contains("REPLACE_ME") {
        return Err(Problem::new(
            "This copy of Angland has no update key built in, so it cannot check an update and will \
             not install one.",
        ));
    }
    let key = PublicKey::decode(key)
        .map_err(|e| Problem::with("The update key built into Angland is not a valid key.", e))?;
    let signature = Signature::decode(signature).map_err(|e| {
        Problem::with(
            "The release's signature could not be read, so the update was not installed.",
            e,
        )
    })?;
    key.verify(sums.as_bytes(), &signature, false).map_err(|e| {
        Problem::with(
            "The release's checksums are not signed by Angland's owner, so the update was not installed.",
            e,
        )
    })
}

/// The SHA-256 of what `from` reads, in lower-case hexadecimal.
pub(super) fn sha256_of(mut from: impl Read) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 << 10];
    loop {
        match from.read(&mut buffer)? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    Ok(hex(&hash.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A new, empty folder in the temporary files.
fn new_folder() -> std::io::Result<PathBuf> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let folder = std::env::temp_dir().join(format!("{FOLDER}{}-{now}", std::process::id()));
    // Not `create_dir_all`: one that is there already is not ours.
    std::fs::create_dir(&folder)?;
    Ok(folder)
}

/// Delete what an update put in `folder`, and the folder if that leaves it
/// empty.
pub(super) fn discard(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.ends_with(".msi")
            || [
                super::install::HELPER,
                super::install::JOB,
                super::install::REPORT,
                super::install::LOG,
            ]
            .contains(&name.as_str());
        if ours {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(folder);
}

/// Fetch the installer of `version` and check it.
fn fetch(from: &From, version: &str, progress: &Progress) -> Result<Ready, Problem> {
    let name = installer_name(version);
    let tag = format!("{}v{version}/", from.releases);
    let sums = open(from, format!("{tag}{CHECKSUMS}"))?
        .body_mut()
        .with_config()
        .limit(MOST_CHECKSUMS)
        .read_to_string()
        .map_err(|e| Problem::with("The release's checksum file could not be read.", e))?;
    // Before anything the checksums say is believed.
    if let Some(key) = &from.key {
        let signature = open(from, format!("{tag}{SIGNATURE}"))
            .map_err(|problem| {
                if problem.text.contains("missing a file") {
                    Problem::with(
                        "This release is not signed, so Angland will not install it.",
                        SIGNATURE,
                    )
                } else {
                    problem
                }
            })?
            .body_mut()
            .with_config()
            .limit(MOST_SIGNATURE)
            .read_to_string()
            .map_err(|e| Problem::with("The release's signature could not be read.", e))?;
        verify_sums(key, &sums, &signature)?;
    }
    let expected = checksum_for(&sums, &name).ok_or_else(|| {
        Problem::with(
            "The release's checksum file does not list the installer.",
            &name,
        )
    })?;
    let mut reply = open(from, format!("{tag}{name}"))?;
    let length = reply.body().content_length().unwrap_or(0);
    progress.total.store(length, Ordering::Relaxed);
    let folder =
        new_folder().map_err(|e| Problem::with("No folder could be made for the download.", e))?;
    let installer = folder.join(&name);
    let saved = save(reply.body_mut().as_reader(), &installer, progress).and_then(|sum| {
        if sum == expected {
            Ok(())
        } else {
            Err(Problem::with(
                "The downloaded installer does not match the release's checksum, so it was \
                 deleted. Nothing was installed.",
                format!("Expected {expected}\nReceived {sum}"),
            ))
        }
    });
    if let Err(problem) = saved {
        discard(&folder);
        return Err(problem);
    }
    Ok(Ready {
        version: version.to_string(),
        folder,
        installer,
        sha256: expected,
    })
}

/// Write what `from` reads to `path`, giving its SHA-256.
fn save(mut from: impl Read, path: &Path, progress: &Progress) -> Result<String, Problem> {
    let unwritten = |e| Problem::with("The download could not be saved.", e);
    let broken = |e| Problem::with("The download stopped before it was complete.", e);
    let mut file = std::fs::File::create_new(path).map_err(unwritten)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 << 10];
    let mut done = 0;
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(Problem::new("Cancelled."));
        }
        let n = from.read(&mut buffer).map_err(broken)?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > MOST_INSTALLER {
            return Err(Problem::new(
                "The download is far larger than an installer.",
            ));
        }
        hash.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(unwritten)?;
        progress.done.store(done, Ordering::Relaxed);
    }
    file.sync_all().map_err(unwritten)?;
    Ok(hex(&hash.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::stand_in_files;

    const INSTALLER: &[u8] = b"not really an installer";

    fn sum() -> String {
        sha256_of(INSTALLER).unwrap()
    }

    fn fetched(files: Vec<(&str, &str, Vec<u8>)>, progress: &Progress) -> Result<Ready, Problem> {
        let from = From {
            releases: format!("{}/", stand_in_files(files)),
            strict: false,
            key: None,
        };
        fetch(&from, "9.1.0", progress)
    }

    const SUMS_PATH: &str = "/v9.1.0/SHA256SUMS.txt";
    const MSI_PATH: &str = "/v9.1.0/Angland-9.1.0-x64.msi";

    #[test]
    fn the_installer_is_fetched_and_matched_with_its_checksum() {
        // The standard test vector.
        assert_eq!(
            sha256_of(&b"abc"[..]).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let sums = format!(
            "{}  Angland-9.1.0-x64-portable.zip\n{}  Angland-9.1.0-x64.msi\n",
            "0".repeat(64),
            sum().to_ascii_uppercase()
        );
        let progress = Progress::default();
        let ready = fetched(
            vec![
                (SUMS_PATH, "200 OK", sums.into_bytes()),
                (MSI_PATH, "200 OK", INSTALLER.to_vec()),
            ],
            &progress,
        )
        .unwrap();
        assert_eq!(std::fs::read(&ready.installer).unwrap(), INSTALLER);
        assert_eq!((ready.version.as_str(), &ready.sha256), ("9.1.0", &sum()));
        assert_eq!(
            progress.done.load(Ordering::Relaxed),
            INSTALLER.len() as u64
        );
        assert_eq!(
            progress.total.load(Ordering::Relaxed),
            INSTALLER.len() as u64
        );
        discard(&ready.folder);
        assert!(!ready.folder.exists());
    }

    #[test]
    fn a_download_that_cannot_be_trusted_or_is_not_wanted_leaves_nothing() {
        let good = format!("{}  Angland-9.1.0-x64.msi\n", sum()).into_bytes();
        let wrong = format!("{}  Angland-9.1.0-x64.msi\n", "0".repeat(64)).into_bytes();
        let other = format!("{}  Angland-9.0.0-x64.msi\n", sum()).into_bytes();
        for (sums, cancel, why) in [
            (wrong, false, "does not match"),
            (other, false, "does not list"),
            (good, true, "Cancelled"),
        ] {
            let progress = Progress::default();
            progress.cancel.store(cancel, Ordering::Relaxed);
            let problem = fetched(
                vec![
                    (SUMS_PATH, "200 OK", sums),
                    (MSI_PATH, "200 OK", INSTALLER.to_vec()),
                ],
                &progress,
            )
            .expect_err(why);
            assert!(problem.text.contains(why), "{why}: {problem:?}");
        }
        let missing = fetched(
            vec![(SUMS_PATH, "404 Not Found", Vec::new())],
            &Progress::default(),
        )
        .unwrap_err();
        assert!(missing.text.contains("missing"), "{missing:?}");
    }

    // Made with minisign 2.0.1, as the real ones are, from keys made for these tests only and
    // whose secret halves were thrown away: `test-key.pub` signed the checksums of `INSTALLER`
    // (`SIGNED_SUMS`), `other-key.pub` signed nothing here.
    const TEST_KEY: &str = include_str!("testdata/test-key.pub");
    const OTHER_KEY: &str = include_str!("testdata/other-key.pub");
    const SIGNATURE_FILE: &str = include_str!("testdata/SHA256SUMS.txt.minisig");
    const SIG_PATH: &str = "/v9.1.0/SHA256SUMS.txt.minisig";

    fn signed_sums() -> String {
        format!("{}  Angland-9.1.0-x64.msi\n", sum())
    }

    /// What fetching from a stand-in that serves `sums` and `signature` (and the installer, which
    /// is asked for only if they are believed) gives, trusting `key`.
    fn fetched_signed(key: &str, sums: &str, signature: (&str, Vec<u8>)) -> Result<Ready, Problem> {
        let from = From {
            releases: format!(
                "{}/",
                stand_in_files(vec![
                    (SUMS_PATH, "200 OK", sums.as_bytes().to_vec()),
                    (SIG_PATH, signature.0, signature.1),
                    (MSI_PATH, "200 OK", INSTALLER.to_vec()),
                ])
            ),
            strict: false,
            key: Some(key.to_string()),
        };
        fetch(&from, "9.1.0", &Progress::default())
    }

    fn ok(signature: &str) -> (&str, Vec<u8>) {
        ("200 OK", signature.as_bytes().to_vec())
    }

    #[test]
    fn a_release_is_installed_only_if_its_checksums_carry_the_owners_signature() {
        // What minisign wrote is accepted, with the line endings it wrote (Windows') or others.
        let ready = fetched_signed(TEST_KEY, &signed_sums(), ok(SIGNATURE_FILE)).unwrap();
        discard(&ready.folder);
        let unix = SIGNATURE_FILE.replace("\r\n", "\n");
        let ready =
            fetched_signed(&TEST_KEY.replace("\r\n", "\n"), &signed_sums(), ok(&unix)).unwrap();
        discard(&ready.folder);

        // A flipped character in the middle of the signature's long line.
        let mut flipped = SIGNATURE_FILE.to_string();
        let at = flipped.find("\n").unwrap() + 400;
        let was = flipped.remove(at);
        flipped.insert(at, if was == 'A' { 'B' } else { 'A' });
        let oversized = format!("{SIGNATURE_FILE}{}", "A".repeat(40 << 10));
        let changed = signed_sums().replace("110", "111");

        for (key, sums, signature, why) in [
            (TEST_KEY, signed_sums(), ok(&flipped), "not installed"),
            (TEST_KEY, changed, ok(SIGNATURE_FILE), "not signed by"),
            (
                OTHER_KEY,
                signed_sums(),
                ok(SIGNATURE_FILE),
                "not signed by",
            ),
            (
                TEST_KEY,
                signed_sums(),
                ok("not a signature"),
                "could not be read",
            ),
            (TEST_KEY, signed_sums(), ok(""), "could not be read"),
            (TEST_KEY, signed_sums(), ok(&oversized), "could not be read"),
            (
                TEST_KEY,
                signed_sums(),
                ("404 Not Found", Vec::new()),
                "is not signed",
            ),
            (
                "not a key",
                signed_sums(),
                ok(SIGNATURE_FILE),
                "not a valid key",
            ),
            (
                UPDATE_KEY,
                signed_sums(),
                ok(SIGNATURE_FILE),
                // The key built in is still the placeholder, or a real one that did not sign this.
                if UPDATE_KEY.contains("REPLACE_ME") {
                    "no update key"
                } else {
                    "not signed by"
                },
            ),
        ] {
            let problem = fetched_signed(key, &sums, signature).expect_err(why);
            assert!(problem.text.contains(why), "{why}: {problem:?}");
            // Refused on the signature, before the installer was asked for or compared.
            assert!(
                !problem.text.contains("downloaded installer"),
                "{problem:?}"
            );
        }
    }

    #[test]
    fn the_key_built_in_is_a_real_key_or_the_placeholder_that_trusts_nothing() {
        assert!(
            UPDATE_KEY.contains("REPLACE_ME") || PublicKey::decode(UPDATE_KEY).is_ok(),
            "{UPDATE_KEY}"
        );
        // Production asks for the signature: a download from GitHub always has a key.
        assert_eq!(key_for(true).as_deref(), Some(UPDATE_KEY));
        assert_eq!(key_for(false), None);
    }

    #[test]
    fn a_redirect_is_followed() {
        let moved = stand_in_files(vec![("/real", "200 OK", INSTALLER.to_vec())]);
        let first = stand_in_files(vec![(
            "/asked",
            "302 Found",
            format!("{moved}/real").into(),
        )]);
        let from = From {
            releases: String::new(),
            strict: false,
            key: None,
        };
        let mut reply = open(&from, format!("{first}/asked")).unwrap();
        assert_eq!(reply.body_mut().read_to_vec().unwrap(), INSTALLER);
    }

    #[test]
    fn only_https_and_this_repositorys_releases_are_allowed() {
        for url in [
            "https://github.com/CodeGator/Angland/releases/download/v1.0.0/SHA256SUMS.txt",
            "https://release-assets.githubusercontent.com/a/b?sig=x%2F..",
            "https://objects.githubusercontent.com/a",
        ] {
            assert!(allowed(url), "{url}");
        }
        for url in [
            "http://github.com/CodeGator/Angland/releases/download/v1.0.0/a.msi",
            "https://github.com/Someone/Angland/releases/download/v1.0.0/a.msi",
            "https://github.com/CodeGator/Angland/releases/download/../../x",
            "https://github.com/CodeGator/Angland/releases/download/%2e%2e/x",
            "https://raw.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com.example.com/a",
            "https://release-assets.githubusercontent.com@example.com/a",
            "https://example.com/release-assets.githubusercontent.com",
            "http://objects.githubusercontent.com/a",
            "/relative",
        ] {
            assert!(!allowed(url), "{url}");
        }
        // The check is made before anything is asked.
        let from = From {
            releases: String::new(),
            strict: true,
            key: None,
        };
        let problem = open(&from, "https://example.com/a".into()).unwrap_err();
        assert!(problem.text.contains("led away"), "{problem:?}");
    }
}
