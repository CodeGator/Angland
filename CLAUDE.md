# Angland: instructions for Claude

Read `HANDOFF.md` before working here (status, decisions, traps) and `docs/development.md` (how the
code works). This file holds the rules that must never be missed.

## Always

- **Build on the current version branch** (`0.2.0` and so on). Make no feature branches and
  suggest none. New *version* branches are made only by a release (below).
- **Version branches stay separate.** Never merge, or suggest merging, an older version branch
  into a newer one. Never commit or push to `main` except as a release does.
- **Stage files by name** (`git add <paths>`), never `git add -A`. Check `git status -s` first.
- **Don't commit or push unless asked.** Don't offer to push, or say how many commits the branch
  is ahead.
- **Every change must build for the browser as well as natively.** `angland-app` is compiled for
  `wasm32-unknown-unknown` (`cargo check --target wasm32-unknown-unknown -p angland-app`). Don't
  add a dependency or a call that exists only on desktop without a `cfg` and a browser answer.
- **Keep `angland-model` free of egui**, and `angland-runtime` free of anything about editing
  (selection, history, files). The designer is built on them, not inside them.
- **The handoff stays short:** current status, open work, standing decisions and serious traps;
  replace lines rather than adding sections. The README stays a summary.
- **Say before a long command** (a test run or a build).
- **Use the latest stable Rust:** if the pin (`RUST_VERSION` in `check.yml` and `release.yml`) is
  behind `rustc --version`, raise the pin in both (and the handoff's line) rather than changing
  code for the older one.
- **No scripted mouse or keyboard** against the desktop, and no sweeps of personal folders, without
  asking. Window screenshots are fine; files the owner must open go in `shots/` (git-ignored).
- **Explain technical options plainly and recommend one** before planning it. Don't assume what
  the owner hasn't said: ask.
- **Checks before saying a change is done:** `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the
  browser check above.

## "Release to GitHub"

Means every step below, in order, **without stopping to ask in between** and without asking for
the next version number, except the signing stop (step 5), which needs the owner's passphrase.
Stop also if a step fails, and say which. A release is not done until it
is published and the next branch exists. These steps are adapted from Dunbrec's and have not yet
been run for Angland: if one doesn't fit, say so rather than improvising.

1. **Check.** The tree is clean but for what is meant to go. The checks above pass.
   `RUST_VERSION` in both workflows matches `rustc --version` (raise it if not).
   `crates/angland-app/src/updates/update-key.pub` holds a real key, not the `REPLACE_ME`
   placeholder (the Release workflow fails while it does).
2. **Merge the version branch into `main`** and push it as the release:
   `git switch main`, `git pull --ff-only`, `git merge --ff-only <version>`, `git push origin
   main`, then `git push origin main:release`. `main` is kept linear. This starts the **Release**
   workflow.
3. **Wait for both workflows** (`gh run list`, `gh run watch <id>`): **Release**, which drafts
   `Angland v<version>`, and **Check** on `main`. Look at both.
4. **Check the draft's assets and checksums** (the installer, the portable zip, the
   web zip and `SHA256SUMS.txt`): download them into a new, empty folder under `target/` and run
   `sha256sum -c SHA256SUMS.txt` there. Don't run what was downloaded; delete that folder once
   the check has passed.
5. **Signing stop (the one place to stop and ask).** The program installs an update only if
   `SHA256SUMS.txt` carries the owner's minisign signature, and only the owner has the key's
   passphrase. Tell the owner to run `powershell -ExecutionPolicy Bypass -File ./tools/sign-release.ps1` in a
   terminal at the repo root (plain `./tools/sign-release.ps1` is blocked by their execution policy; it
   checks the draft's files against `SHA256SUMS.txt`, asks for the passphrase, signs, checks the
   signature against the key in the repo and uploads `SHA256SUMS.txt.minisig`), and wait. Then check
   `gh release view v<version> --json assets` lists `SHA256SUMS.txt.minisig`. Never ask for the
   passphrase, read the secret key, copy `%USERPROFILE%\.minisign` anywhere unless the owner asks
   (their backup is `F:\Angland Key`), or put the key in a workflow. Re-running the
   Release workflow on the draft deletes the signature: sign again.
6. **Publish it:** `gh release edit v<version> --draft=false --latest`. Not before the draft lists
   `SHA256SUMS.txt.minisig`: an unsigned release can't be installed by anyone. Check the tag
   `v<version>` is on the pushed commit. A published release and its tag can't be changed; if
   something is wrong, raise the version.
7. **Start the next version branch** from `main`: `git switch -c <next> main`, `<next>` being the
   next minor number unless told otherwise. First commit: `cargo xtask version set <next>`, update
   the version sentences at the top of `HANDOFF.md`, stage those files by name and commit as
   "Start X.Y.Z: bump the version", then `git push -u origin <next>`. The release workflow refuses
   to build while `Cargo.toml` matches a published release.
8. **Move open pull requests** to the new branch (`gh pr edit <number> --base <next>`).
9. **Delete the old version branch**, locally and on GitHub, only if no open pull request targets
   it and all its commits are in `main` (`git branch --merged main`).
10. **Report** the link, the checksum and workflow results, the current branch, that the bump
   commit was pushed, and anything left undone.
