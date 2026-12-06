use async_channel::Sender;

use relget_core::dnf::{Escalation, InstallOutcome, PlanAction, RemovalOutcome};
use relget_core::error::Result;
use relget_core::operations::{AppSnapshot, Operations, PreparedInstall};
use relget_core::paths::Paths;
use relget_core::progress::Progress;

#[derive(Debug)]
pub enum ProgressEvent {
    Download { downloaded: u64, total: Option<u64> },
    Transaction(String),
}

#[derive(Debug)]
pub enum UiEvent {
    List(Vec<AppSnapshot>),
    Checked {
        list: Vec<AppSnapshot>,
        warnings: Vec<String>,
    },
    Prepared {
        generation: u64,
        created: bool,
        prepared: Box<PreparedInstall>,
    },
    Progress {
        generation: u64,
        event: ProgressEvent,
    },
    Installed {
        generation: u64,
        evr: String,
    },
    Removed {
        generation: u64,
        package: String,
    },
    Error {
        generation: Option<u64>,
        message: String,
    },
}

struct GuiProgress {
    sender: Sender<UiEvent>,
    generation: u64,
}

impl Progress for GuiProgress {
    fn download(&mut self, downloaded: u64, total: Option<u64>) {
        let _ = self.sender.try_send(UiEvent::Progress {
            generation: self.generation,
            event: ProgressEvent::Download { downloaded, total },
        });
    }

    fn transaction_line(&mut self, line: &str) {
        let _ = self.sender.try_send(UiEvent::Progress {
            generation: self.generation,
            event: ProgressEvent::Transaction(line.to_owned()),
        });
    }
}

pub fn spawn_list(paths: Paths, sender: Sender<UiEvent>) {
    std::thread::spawn(move || {
        let result = (|| -> Result<Vec<AppSnapshot>> {
            let operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.list()
        })();

        let _ = match result {
            Ok(list) => sender.send_blocking(UiEvent::List(list)),
            Err(error) => sender.send_blocking(UiEvent::Error {
                generation: None,
                message: error.to_string(),
            }),
        };
    });
}

pub fn spawn_check(paths: Paths, sender: Sender<UiEvent>, app_id: Option<String>) {
    std::thread::spawn(move || {
        let result = (|| -> Result<(Vec<AppSnapshot>, Vec<String>)> {
            let mut operations = Operations::open(paths, Escalation::Pkexec)?;
            let reports = operations.check(app_id.as_deref())?;
            let warnings = reports
                .into_iter()
                .filter_map(|report| report.warning)
                .collect();
            let list = operations.list()?;
            Ok((list, warnings))
        })();

        let _ = match result {
            Ok((list, warnings)) => sender.send_blocking(UiEvent::Checked { list, warnings }),
            Err(error) => sender.send_blocking(UiEvent::Error {
                generation: None,
                message: error.to_string(),
            }),
        };
    });
}

pub fn spawn_prepare(
    paths: Paths,
    sender: Sender<UiEvent>,
    app_id: String,
    generation: u64,
    created: bool,
) {
    std::thread::spawn(move || {
        let mut progress = GuiProgress {
            sender: sender.clone(),
            generation,
        };
        let result = (|| -> Result<PreparedInstall> {
            let mut operations = Operations::open(paths.clone(), Escalation::Pkexec)?;
            operations.prepare_install(&app_id, &mut progress)
        })();

        let _ = match result {
            Ok(prepared) => {
                if created && prepared.plan.action == PlanAction::UpToDate {
                    cleanup_new_source(&paths, &app_id);
                }
                sender.send_blocking(UiEvent::Prepared {
                    generation,
                    created,
                    prepared: Box::new(prepared),
                })
            }
            Err(error) => {
                let mut message = error.to_string();
                if created {
                    cleanup_new_source(&paths, &app_id);
                    message.push_str(
                        "\n\nThe new source was removed because the install did not complete.",
                    );
                }
                sender.send_blocking(UiEvent::Error {
                    generation: Some(generation),
                    message,
                })
            }
        };
    });
}

pub fn spawn_execute(
    paths: Paths,
    sender: Sender<UiEvent>,
    prepared: PreparedInstall,
    generation: u64,
    created: bool,
) {
    std::thread::spawn(move || {
        let mut progress = GuiProgress {
            sender: sender.clone(),
            generation,
        };
        let result = (|| -> Result<InstallOutcome> {
            let mut operations = Operations::open(paths.clone(), Escalation::Pkexec)?;
            operations.execute_install(&prepared, &mut progress)
        })();

        let _ = match result {
            Ok(outcome) => sender.send_blocking(UiEvent::Installed {
                generation,
                evr: outcome.package.evr.to_string(),
            }),
            Err(error) => {
                let mut message = error.to_string();
                if created {
                    cleanup_new_source(&paths, &prepared.app.id);
                    message.push_str(
                        "\n\nThe new source was removed because the install did not complete.",
                    );
                }
                sender.send_blocking(UiEvent::Error {
                    generation: Some(generation),
                    message,
                })
            }
        };
    });
}

pub fn spawn_untrack(paths: Paths, sender: Sender<UiEvent>, app_id: String) {
    std::thread::spawn(move || {
        let result = (|| -> Result<Vec<AppSnapshot>> {
            let mut operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.untrack(&app_id)?;
            operations.list()
        })();

        let _ = match result {
            Ok(list) => sender.send_blocking(UiEvent::List(list)),
            Err(error) => sender.send_blocking(UiEvent::Error {
                generation: None,
                message: error.to_string(),
            }),
        };
    });
}

fn cleanup_new_source(paths: &Paths, app_id: &str) {
    if let Ok(mut operations) = Operations::open(paths.clone(), Escalation::Pkexec) {
        let _ = operations.untrack(app_id);
    }
}

pub fn spawn_remove(paths: Paths, sender: Sender<UiEvent>, app_id: String, generation: u64) {
    std::thread::spawn(move || {
        let mut progress = GuiProgress {
            sender: sender.clone(),
            generation,
        };
        let result = (|| -> Result<RemovalOutcome> {
            let mut operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.remove(&app_id, &mut progress)
        })();

        let _ = match result {
            Ok(outcome) => sender.send_blocking(UiEvent::Removed {
                generation,
                package: outcome.package,
            }),
            Err(error) => sender.send_blocking(UiEvent::Error {
                generation: Some(generation),
                message: error.to_string(),
            }),
        };
    });
}
