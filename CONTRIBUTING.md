# Contributing to Angland

Bug reports, ideas and pull requests are welcome.

## Reporting a problem

Use the [Issues page](https://github.com/CodeGator/Angland/issues), and attach the `.frx` file
when you can share it.

## Before you write code

For anything larger than a small fix, open an issue first and agree on the approach. It saves you
from building something that can't be taken.

## Making a pull request

1. Fork the repository.
2. Start your branch from the **current version branch**: the one named after the highest version
   number, such as `0.2.0`. Not from `main`, which holds the last release.
3. Make your change, with tests where they make sense. If it changes what the user guide
   describes, change the guide too (`crates/angland-app/src/guide.rs`).
4. Make sure it still builds for the browser as well as natively, since the designer runs in both:

   ```sh
   cargo check --target wasm32-unknown-unknown -p angland-app
   ```

5. Run the checks:

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

6. Open the pull request **against that version branch**. GitHub suggests `main`, so change the
   base branch before you create it.

Keep each pull request to one subject, and leave the version number alone. The
[development notes](docs/development.md) describe how the code is laid out and how to build it.

GitHub runs the checks on your pull request once a maintainer has approved the run. If a new
version branch appears while yours is open, the maintainer may move your pull request to it.

## Licence

Angland is free software under the
[GNU General Public License, version 3 or later](LICENSE). By contributing, you agree that your
contribution is licensed under those terms, and you confirm that you have the right to submit it.

Don't add code, fonts, pictures or other material copied from somewhere else unless its licence
allows it under these terms, and say in the pull request where it came from.

## Credit

If you would like to be listed in `CONTRIBUTORS.md`, add your line in your pull request, under the
name you want to be shown by.
