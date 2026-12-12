//! Results from the background threads, applied to the state on the UI thread.

use rune::Tx;

use crate::state::*;
use crate::worker::{OpenError, Reply};

/// Apply every reply that arrived; true when anything changed.
pub fn drain(s: &mut App, _tx: &mut Tx) -> bool {
    drain_now(s)
}

pub fn drain_now(s: &mut App) -> bool {
    let replies = s.worker.drain();
    let any = !replies.is_empty();
    for r in replies {
        apply(s, r);
    }
    any
}

fn apply(s: &mut App, r: Reply) {
    match r {
        Reply::Opened(Ok((book, profiles, mode))) => {
            s.welcome.busy = false;
            s.unlock = Unlock::default();
            s.key_mode = mode;
            s.on_opened(book, profiles);
            crate::boot::after_open(s);
        }
        Reply::Opened(Err(OpenError::WrongKey)) => {
            s.unlock.busy = false;
            if s.phase == Phase::Locked {
                s.unlock.error = Some("That passphrase didn't unlock the ledger.".into());
                s.unlock.passphrase = rune::TextEdit::new("");
                s.unlock.passphrase.focused = true;
            } else {
                s.phase = Phase::Failed("The ledger's key doesn't open it. If you restored the data folder from another computer, restore its keychain entry too, or use a backup.".into());
            }
        }
        Reply::Opened(Err(OpenError::Other(e))) => {
            s.welcome.busy = false;
            s.unlock.busy = false;
            match s.phase {
                Phase::Welcome => s.welcome.error = Some(e),
                Phase::Locked => s.unlock.error = Some(e),
                _ => s.phase = Phase::Failed(e),
            }
        }
        Reply::PassphraseChanged(r) => {
            if let Some(Dialog::Passphrase(f)) = &mut s.dialog {
                f.busy = false;
            }
            match r {
                Ok(mode) => {
                    s.key_mode = Some(mode);
                    s.dialog = None;
                    let msg = match mode {
                        cw_core::KeyMode::Passphrase => "Passphrase set. You'll enter it each time Copperwick opens.",
                        cw_core::KeyMode::Keychain => "Passphrase removed. The ledger key is in your system keychain.",
                        cw_core::KeyMode::KeyFile => "Passphrase removed. The ledger key is in a private key file.",
                    };
                    s.toast(msg, ToastKind::Success);
                }
                Err(e) => {
                    if let Some(Dialog::Passphrase(f)) = &mut s.dialog {
                        f.error = Some(e);
                    }
                }
            }
        }
        Reply::Saved(Err(e)) => s.toast(format!("Couldn't save: {e}"), ToastKind::Error),
        Reply::Saved(Ok(())) => {}
        Reply::BackedUp(Ok(b)) => {
            if b.reason == "manual" {
                s.toast(format!("Backed up to {}", b.path.display()), ToastKind::Success);
            }
            s.worker.send(crate::worker::Job::ListBackups { dir: s.paths.backups() });
        }
        Reply::BackedUp(Err(e)) => s.toast(format!("Backup failed: {e}"), ToastKind::Error),
        Reply::Backups(list) => s.backups = list,
        Reply::Restored(Ok(book)) => {
            s.undo.clear();
            s.redo.clear();
            let profiles = std::mem::take(&mut s.profiles);
            s.on_opened(book, profiles);
            s.toast("Restored from the backup.", ToastKind::Success);
        }
        Reply::Restored(Err(e)) => s.toast(e, ToastKind::Error),
        Reply::Rekeyed(_) => {}
        Reply::Answered(r) => {
            s.ask.pending = None;
            match r {
                Ok(a) => {
                    s.ask.history.insert(0, a);
                    s.ask.history.truncate(20);
                    s.ask.error = None;
                }
                Err(e) => s.ask.error = Some(e),
            }
        }
        Reply::Wrote { label, path, result } => match (label.as_str(), result) {
            (l, Ok(())) if l.starts_with("export") => {
                s.toast(format!("Exported to {}", path.display()), ToastKind::Success);
            }
            (_, Err(e)) => s.toast(format!("Couldn't write {}: {e}", path.display()), ToastKind::Error),
            _ => {}
        },
        Reply::ImportRead { path, result } => crate::ui::import::on_file_read(s, path, result),
        Reply::ModelLoaded(Ok(desc)) => s.ai = AiStatus::Ready(desc),
        Reply::ModelLoaded(Err(e)) => s.ai = AiStatus::Failed(e),
        Reply::Planned { question, result, ms } => crate::ui::ask::on_model_plan(s, question, result, ms),
        Reply::DownloadProgress(p) => {
            s.ai = AiStatus::Downloading { done: p.done, total: p.total, rate: p.rate, verifying: p.verifying };
        }
        Reply::Downloaded(Ok(spec)) => {
            s.installed_models.insert(spec.id);
            s.settings.model = Some(spec.id.to_string());
            s.save_settings();
            s.ai = AiStatus::Loading;
            s.worker.send(crate::worker::Job::LoadModel {
                path: cw_llm::model_path(&s.paths.models(), spec),
                gpu: s.settings.use_gpu,
            });
            s.toast(format!("{} is ready on this computer.", spec.name), ToastKind::Success);
        }
        Reply::Downloaded(Err(e)) => {
            s.ai = if e.contains("cancelled") { AiStatus::Missing } else { AiStatus::Failed(e.clone()) };
            if !e.contains("cancelled") {
                s.toast(e, ToastKind::Error);
            }
        }
        Reply::ModelRemoved(spec) => {
            s.installed_models.remove(spec.id);
            if crate::boot::chosen_model(&s.paths, &s.settings).id == spec.id {
                s.ai = AiStatus::Missing;
            }
            s.toast(format!("Removed {}", spec.name), ToastKind::Info);
        }
        Reply::InstalledModels(set) => {
            s.installed_models = set;
        }
        Reply::UpdateChecked(Ok(m)) => {
            if cw_update::compare_versions(&m.version, env!("CARGO_PKG_VERSION")) == std::cmp::Ordering::Greater {
                s.toast(format!("Copperwick {} is available. See Settings → About.", m.version), ToastKind::Info);
                s.update = UpdateState::Available(m);
            } else {
                s.update = UpdateState::UpToDate;
            }
        }
        Reply::UpdateChecked(Err(e)) => s.update = UpdateState::Failed(e),
    }
}
