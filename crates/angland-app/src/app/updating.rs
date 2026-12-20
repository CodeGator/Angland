//! Updating Angland from inside it: closing for the downloaded installer, remembering which
//! file was open, and opening it again afterwards. The pieces that ask GitHub, download and
//! install are in `updates`.

use super::*;
use crate::updates::install::{self, Outcome, Report, Session};
use crate::updates::{self, Step};

impl App {
    /// The boxes of checking for, downloading and starting an update.
    pub(super) fn update_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(check) = &mut self.update_check {
            match check.show(ctx, &self.updater) {
                Step::Stay => {}
                Step::Close => self.update_check = None,
                Step::Install(ready) => {
                    self.update_check = None;
                    self.update_ready = Some(ready);
                    // Asks about unsaved work first.
                    self.request(ctx, Leave::Update);
                    ctx.request_repaint();
                }
            }
        }
        if self.update_blocked
            && let Some(again) = updates::ask_to_close_others(ctx)
        {
            self.update_blocked = false;
            if again {
                // Nothing could be changed while the box was up.
                self.install_update(ctx);
            } else {
                self.cancel_update();
            }
            ctx.request_repaint();
        }
        self.drop_unwanted_update();
    }

    /// Whether a box of the updating is up, so that the rest of the program waits.
    pub(super) fn updating(&self) -> bool {
        self.update_check.is_some() || self.update_blocked
    }

    /// Give up an update, so that nothing installs it later.
    pub(super) fn cancel_update(&mut self) {
        self.update_blocked = false;
        if let Some(ready) = self.update_ready.take() {
            updates::discard(&ready);
        }
    }

    /// An update whose question about unsaved work is no longer being asked (answered "Cancel",
    /// or the save was cancelled) is given up.
    fn drop_unwanted_update(&mut self) {
        let wanted = |leave: Option<Leave>| leave == Some(Leave::Update);
        if self.update_ready.is_some()
            && !self.update_blocked
            && !wanted(self.source.ask)
            && !wanted(self.source.after_save)
        {
            self.cancel_update();
        }
    }

    /// Unsaved work is dealt with: start the helper and close.
    pub(super) fn install_update(&mut self, ctx: &egui::Context) {
        let Some(ready) = self.update_ready.clone() else {
            return;
        };
        let failed = |why: String| {
            format!("Could not update Angland: {why} Nothing was installed; Angland stays open.")
        };
        match (self.updater.others)() {
            Ok(false) => {}
            Ok(true) => {
                self.update_blocked = true;
                return;
            }
            Err(e) => {
                self.problem(failed(e));
                self.cancel_update();
                return;
            }
        }
        let started = install::prepare(&ready, self.session())
            .and_then(|(helper, job)| (self.updater.launch)(&helper, &job));
        match started {
            Ok(()) => {
                // The helper has the download from here on.
                self.update_ready = None;
                self.source.may_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                self.problem(failed(e.to_string()));
                self.cancel_update();
            }
        }
    }

    /// What is open now, to be opened again after the update: the file the document is saved in.
    fn session(&self) -> Session {
        self.source.path.clone()
    }

    /// Started again by the update's helper, with the report it left: open again what was open,
    /// and say how it went.
    pub fn after_update(&mut self, report: &std::path::Path) {
        let Some(Report {
            version,
            outcome,
            log,
            session,
        }) = install::take_report(report)
        else {
            return;
        };
        if let Some(file) = session.filter(|f| f.is_file()) {
            self.files.open_path(&file);
        }
        match outcome {
            Outcome::Installed => self.status = format!("Updated to Angland {version}."),
            Outcome::RestartNeeded => self.problem(format!(
                "Angland {version} is installed once Windows has restarted."
            )),
            Outcome::Cancelled => self.problem(format!(
                "Angland {version} was not installed: the installation was cancelled, or the \
                 administrator's permission was not given. You still have the version you had."
            )),
            Outcome::Failed(why) => {
                let log = if log.is_file() {
                    format!(" The installer's log is {}.", log.display())
                } else {
                    String::new()
                };
                self.problem(format!(
                    "The update failed: Angland {version} was not installed. You still have the \
                     version you had. {why}{log}"
                ));
            }
        }
    }
}
