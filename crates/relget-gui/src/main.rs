use std::cell::RefCell;
use std::rc::Rc;

use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;
use async_channel::Sender;
use gtk::glib;

use relget_core::dnf::{Escalation, InstallOutcome, PlanAction, RemovalOutcome};
use relget_core::domain::SelectionPolicy;
use relget_core::error::Result;
use relget_core::operations::{AppSnapshot, Operations, PreparedInstall};
use relget_core::paths::Paths;
use relget_core::progress::Progress;
use relget_core::version::UpdateStatus;

#[derive(Debug)]
enum ProgressEvent {
    Download { downloaded: u64, total: Option<u64> },
    Transaction(String),
}

#[derive(Debug)]
enum UiEvent {
    List(Vec<AppSnapshot>),
    Checked {
        list: Vec<AppSnapshot>,
        warnings: Vec<String>,
    },
    Toast(String),
    Prepared(Box<PreparedInstall>),
    Installed {
        evr: String,
    },
    Removed {
        package: String,
    },
    Progress(ProgressEvent),
    Error(String),
}

struct GuiProgress {
    sender: Sender<UiEvent>,
}

impl Progress for GuiProgress {
    fn download(&mut self, downloaded: u64, total: Option<u64>) {
        let _ = self
            .sender
            .try_send(UiEvent::Progress(ProgressEvent::Download {
                downloaded,
                total,
            }));
    }

    fn transaction_line(&mut self, line: &str) {
        let _ = self
            .sender
            .try_send(UiEvent::Progress(ProgressEvent::Transaction(
                line.to_owned(),
            )));
    }
}

struct Ui {
    window: adw::ApplicationWindow,
    paths: Paths,
    list: gtk::ListBox,
    stack: gtk::Stack,
    toast: adw::ToastOverlay,
    sender: Sender<UiEvent>,
    activity: Rc<RefCell<Option<Rc<Activity>>>>,
}

fn set_accessible_name<W>(widget: &W, name: &str)
where
    W: IsA<gtk::Widget> + IsA<gtk::Accessible>,
{
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
}

fn main() -> glib::ExitCode {
    glib::set_application_name("relget");
    glib::set_prgname(Some("relget"));

    let app = adw::Application::builder()
        .application_id("org.sobatlinux.Relget")
        .build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &adw::Application) {
    let paths = match Paths::resolve() {
        Ok(paths) => paths,
        Err(error) => {
            show_startup_error(app, &error.to_string());
            return;
        }
    };
    if let Err(error) = paths.ensure() {
        show_startup_error(app, &error.to_string());
        return;
    }

    let (sender, receiver) = async_channel::unbounded();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("relget")
        .default_width(920)
        .default_height(700)
        .build();

    let header = adw::HeaderBar::new();
    let add_button = gtk::Button::from_icon_name("list-add-symbolic");
    add_button.set_tooltip_text(Some("Add application"));
    set_accessible_name(&add_button, "Add repository");
    let check_button = gtk::Button::from_icon_name("view-refresh-symbolic");
    check_button.set_tooltip_text(Some("Check all applications"));
    set_accessible_name(&check_button, "Check all applications");
    header.pack_start(&add_button);
    header.pack_end(&check_button);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .build();

    let empty_button = gtk::Button::with_label("Add your first application");
    empty_button.add_css_class("pill");
    empty_button.add_css_class("suggested-action");
    set_accessible_name(&empty_button, "Add your first application");
    let empty = adw::StatusPage::builder()
        .icon_name("application-x-executable-symbolic")
        .title("No applications tracked")
        .description("Add a GitHub repository to start tracking releases.")
        .child(&empty_button)
        .build();

    let stack = gtk::Stack::new();
    stack.add_named(&scrolled, Some("list"));
    stack.add_named(&empty, Some("empty"));
    stack.set_visible_child_name("empty");

    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&stack));

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&toast));
    window.set_content(Some(&toolbar));

    let activity = Rc::new(RefCell::new(None));
    let ui = Rc::new(Ui {
        window: window.clone(),
        paths: paths.clone(),
        list: list.clone(),
        stack: stack.clone(),
        toast: toast.clone(),
        sender: sender.clone(),
        activity,
    });

    {
        let ui = Rc::clone(&ui);
        add_button.connect_clicked(move |_| show_add_dialog(&ui));
    }
    {
        let ui = Rc::clone(&ui);
        empty_button.connect_clicked(move |_| show_add_dialog(&ui));
    }
    {
        let ui = Rc::clone(&ui);
        check_button.connect_clicked(move |_| {
            ui.toast
                .add_toast(adw::Toast::new("Checking applications…"));
            spawn_check(ui.paths.clone(), ui.sender.clone(), None);
        });
    }

    let ui_events = Rc::clone(&ui);
    glib::spawn_future_local(async move {
        while let Ok(event) = receiver.recv().await {
            handle_event(&ui_events, event);
        }
    });

    spawn_list(paths, sender);
    window.present();
}

fn handle_event(ui: &Rc<Ui>, event: UiEvent) {
    match event {
        UiEvent::List(snapshots) => render_list(ui, snapshots),
        UiEvent::Checked { list, warnings } => {
            render_list(ui, list);
            for warning in warnings {
                eprintln!("warning: {warning}");
                ui.toast.add_toast(adw::Toast::new(&warning));
            }
        }
        UiEvent::Toast(message) => {
            ui.toast.add_toast(adw::Toast::new(&message));
        }
        UiEvent::Prepared(prepared) => {
            let prepared = *prepared;
            if prepared.plan.action == PlanAction::UpToDate {
                close_activity(ui);
                ui.toast.add_toast(adw::Toast::new(&format!(
                    "{} is already up to date",
                    prepared.app.id
                )));
                spawn_list(ui.paths.clone(), ui.sender.clone());
                return;
            }
            if let Some(activity) = ui.activity.borrow().as_ref() {
                activity.set_prepared(prepared);
            }
        }
        UiEvent::Progress(event) => {
            if let Some(activity) = ui.activity.borrow().as_ref() {
                match event {
                    ProgressEvent::Download { downloaded, total } => {
                        activity.set_download(downloaded, total);
                    }
                    ProgressEvent::Transaction(line) => activity.append(&line),
                }
            }
        }
        UiEvent::Installed { evr } => {
            close_activity(ui);
            ui.toast
                .add_toast(adw::Toast::new(&format!("Installed {evr}")));
            spawn_list(ui.paths.clone(), ui.sender.clone());
        }
        UiEvent::Removed { package } => {
            close_activity(ui);
            ui.toast
                .add_toast(adw::Toast::new(&format!("Removed {package}")));
            spawn_list(ui.paths.clone(), ui.sender.clone());
        }
        UiEvent::Error(message) => {
            eprintln!("error: {message}");
            close_activity(ui);
            show_error(&ui.window, "Operation failed", &message);
        }
    }
}

fn close_activity(ui: &Ui) {
    let activity = ui.activity.borrow_mut().take();
    if let Some(activity) = activity {
        activity.close();
    }
}

fn render_list(ui: &Rc<Ui>, snapshots: Vec<AppSnapshot>) {
    while let Some(child) = ui.list.first_child() {
        ui.list.remove(&child);
    }

    ui.stack.set_visible_child_name(if snapshots.is_empty() {
        "empty"
    } else {
        "list"
    });

    for snapshot in snapshots {
        let upstream = snapshot
            .app
            .upstream_version
            .as_deref()
            .unwrap_or("unknown");
        let installed = snapshot
            .installed_version
            .as_deref()
            .unwrap_or("not installed");
        let subtitle = format!("upstream {upstream} · installed {installed}");

        let row = adw::ActionRow::builder()
            .title(&snapshot.app.id)
            .subtitle(&subtitle)
            .build();
        row.set_activatable(false);

        let status = gtk::Label::new(Some(status_label(snapshot.status)));
        status.add_css_class(status_class(snapshot.status));
        row.add_suffix(&status);

        let check = gtk::Button::from_icon_name("view-refresh-symbolic");
        check.set_tooltip_text(Some("Check this application"));
        set_accessible_name(&check, &format!("Check {}", snapshot.app.id));
        let install_label = match snapshot.status {
            UpdateStatus::UpdateAvailable => "Update",
            UpdateStatus::UpToDate => "Up to date",
            _ => "Install",
        };
        let install = gtk::Button::with_label(install_label);
        install.set_sensitive(!matches!(snapshot.status, UpdateStatus::UpToDate));
        set_accessible_name(&install, &format!("Install {}", snapshot.app.id));
        let remove = gtk::Button::from_icon_name("user-trash-symbolic");
        remove.set_tooltip_text(Some("Remove package"));
        remove.set_sensitive(snapshot.app.package_name.is_some());
        set_accessible_name(&remove, &format!("Remove {}", snapshot.app.id));

        let app_id = snapshot.app.id.clone();

        {
            let paths = ui.paths.clone();
            let sender = ui.sender.clone();
            let check_id = app_id.clone();
            check.connect_clicked(move |_| {
                let _ = sender.try_send(UiEvent::Toast(format!("Checking {check_id}…")));
                spawn_check(paths.clone(), sender.clone(), Some(check_id.clone()));
            });
        }

        {
            let paths = ui.paths.clone();
            let sender = ui.sender.clone();
            let activity = Rc::clone(&ui.activity);
            let window = ui.window.downgrade();
            let app_id = app_id.clone();
            install.connect_clicked(move |_| {
                if activity.borrow().is_some() {
                    return;
                }
                let Some(parent) = window.upgrade() else {
                    return;
                };
                let dialog = Activity::new(
                    &parent,
                    &format!("Preparing {app_id}"),
                    paths.clone(),
                    sender.clone(),
                    Rc::clone(&activity),
                );
                *activity.borrow_mut() = Some(Rc::clone(&dialog));
                spawn_prepare(paths.clone(), sender.clone(), app_id.clone());
            });
        }

        {
            let paths = ui.paths.clone();
            let sender = ui.sender.clone();
            let activity = Rc::clone(&ui.activity);
            let window = ui.window.downgrade();
            let app_id = app_id.clone();
            let package = snapshot.app.package_name.clone();
            remove.connect_clicked(move |_| {
                let Some(parent) = window.upgrade() else {
                    return;
                };
                let Some(package) = package.clone() else {
                    show_error(
                        &parent,
                        "Cannot remove",
                        "No package is recorded for this application.",
                    );
                    return;
                };

                let paths = paths.clone();
                let sender = sender.clone();
                let activity = Rc::clone(&activity);
                let app_id = app_id.clone();
                let dialog_parent = parent.clone();
                let dialog_package = package.clone();
                confirm_remove(&parent, &package, move || {
                    if activity.borrow().is_some() {
                        return;
                    }
                    let dialog = Activity::new(
                        &dialog_parent,
                        &format!("Removing {dialog_package}"),
                        paths.clone(),
                        sender.clone(),
                        Rc::clone(&activity),
                    );
                    *activity.borrow_mut() = Some(Rc::clone(&dialog));
                    spawn_remove(paths.clone(), sender.clone(), app_id.clone());
                });
            });
        }

        row.add_suffix(&check);
        row.add_suffix(&install);
        row.add_suffix(&remove);
        ui.list.append(&row);
    }
}

fn show_add_dialog(ui: &Rc<Ui>) {
    let window = gtk::Window::builder()
        .title("Add application")
        .transient_for(&ui.window)
        .modal(true)
        .default_width(560)
        .build();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new("Add application", "")));
    window.set_titlebar(Some(&header));

    let source = gtk::Entry::new();
    source.set_placeholder_text(Some("github:owner/repo"));
    set_accessible_name(&source, "GitHub repository");
    let asset = gtk::Entry::new();
    asset.set_placeholder_text(Some("optional asset regex"));
    set_accessible_name(&asset, "Asset override");
    let prerelease = gtk::CheckButton::with_label("Allow prereleases");
    set_accessible_name(&prerelease, "Allow prereleases");
    let error_label = gtk::Label::new(None);
    error_label.add_css_class("error");
    error_label.set_wrap(true);
    error_label.set_visible(false);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    content.append(&gtk::Label::new(Some("GitHub repository")));
    content.append(&source);
    content.append(&gtk::Label::new(Some("Asset override (optional)")));
    content.append(&asset);
    content.append(&prerelease);
    content.append(&error_label);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Cancel");
    set_accessible_name(&cancel, "Cancel");
    let add = gtk::Button::with_label("Add");
    add.add_css_class("suggested-action");
    set_accessible_name(&add, "Add");
    buttons.append(&cancel);
    buttons.append(&add);
    content.append(&buttons);
    window.set_child(Some(&content));

    {
        let window = window.downgrade();
        cancel.connect_clicked(move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        });
    }

    let paths = ui.paths.clone();
    let sender = ui.sender.clone();
    let window_add = window.downgrade();
    add.connect_clicked(move |_| {
        let source_text = source.text().to_string();
        let asset_text = asset.text().trim().to_owned();
        let policy = SelectionPolicy {
            prereleases: prerelease.is_active(),
            asset_override: (!asset_text.is_empty()).then_some(asset_text),
            ..SelectionPolicy::default()
        };

        let result = (|| -> Result<()> {
            let mut operations = Operations::open(paths.clone(), Escalation::Pkexec)?;
            operations.add_source(&source_text, policy)?;
            Ok(())
        })();

        match result {
            Ok(()) => {
                if let Some(window) = window_add.upgrade() {
                    window.close();
                }
                spawn_list(paths.clone(), sender.clone());
            }
            Err(error) => {
                error_label.set_text(&error.to_string());
                error_label.set_visible(true);
            }
        }
    });

    window.present();
}

fn confirm_remove<P, F>(parent: &P, package: &str, on_confirm: F)
where
    P: IsA<gtk::Widget>,
    F: FnOnce() + 'static,
{
    let dialog = adw::AlertDialog::new(
        Some("Remove package?"),
        Some(&format!("Remove {package} and forget this application?")),
    );
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("remove", "Remove");
    dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let callback = RefCell::new(Some(on_confirm));
    dialog.choose(
        Some(parent),
        None::<&gtk::gio::Cancellable>,
        move |response| {
            if response.as_str() == "remove" {
                if let Some(callback) = callback.borrow_mut().take() {
                    callback();
                }
            }
        },
    );
}

fn show_error<P>(parent: &P, title: &str, message: &str)
where
    P: IsA<gtk::Widget>,
{
    let dialog = adw::AlertDialog::new(Some(title), Some(message));
    dialog.add_response("close", "Close");
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog.choose(Some(parent), None::<&gtk::gio::Cancellable>, |_| {});
}

fn show_startup_error(app: &adw::Application, message: &str) {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("relget")
        .default_width(560)
        .default_height(320)
        .build();
    let status = adw::StatusPage::builder()
        .icon_name("dialog-error-symbolic")
        .title("relget could not start")
        .description(message)
        .build();
    window.set_content(Some(&status));
    window.present();
}

fn spawn_list(paths: Paths, sender: Sender<UiEvent>) {
    std::thread::spawn(move || {
        let result = (|| -> Result<Vec<AppSnapshot>> {
            let operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.list()
        })();

        let _ = match result {
            Ok(list) => sender.send_blocking(UiEvent::List(list)),
            Err(error) => sender.send_blocking(UiEvent::Error(error.to_string())),
        };
    });
}

fn spawn_check(paths: Paths, sender: Sender<UiEvent>, app_id: Option<String>) {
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
            Err(error) => sender.send_blocking(UiEvent::Error(error.to_string())),
        };
    });
}

fn spawn_prepare(paths: Paths, sender: Sender<UiEvent>, app_id: String) {
    std::thread::spawn(move || {
        let mut progress = GuiProgress {
            sender: sender.clone(),
        };
        let result = (|| -> Result<PreparedInstall> {
            let mut operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.prepare_install(&app_id, &mut progress)
        })();

        let _ = match result {
            Ok(prepared) => sender.send_blocking(UiEvent::Prepared(Box::new(prepared))),
            Err(error) => sender.send_blocking(UiEvent::Error(error.to_string())),
        };
    });
}

fn spawn_execute(paths: Paths, sender: Sender<UiEvent>, prepared: PreparedInstall) {
    std::thread::spawn(move || {
        let mut progress = GuiProgress {
            sender: sender.clone(),
        };
        let result = (|| -> Result<InstallOutcome> {
            let mut operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.execute_install(&prepared, &mut progress)
        })();

        let _ = match result {
            Ok(outcome) => sender.send_blocking(UiEvent::Installed {
                evr: outcome.package.evr.to_string(),
            }),
            Err(error) => sender.send_blocking(UiEvent::Error(error.to_string())),
        };
    });
}

fn spawn_remove(paths: Paths, sender: Sender<UiEvent>, app_id: String) {
    std::thread::spawn(move || {
        let mut progress = GuiProgress {
            sender: sender.clone(),
        };
        let result = (|| -> Result<RemovalOutcome> {
            let mut operations = Operations::open(paths, Escalation::Pkexec)?;
            operations.remove(&app_id, &mut progress)
        })();

        let _ = match result {
            Ok(outcome) => sender.send_blocking(UiEvent::Removed {
                package: outcome.package,
            }),
            Err(error) => sender.send_blocking(UiEvent::Error(error.to_string())),
        };
    });
}

struct Activity {
    window: gtk::Window,
    progress: gtk::ProgressBar,
    log: gtk::TextView,
    install: gtk::Button,
    prepared: Rc<RefCell<Option<PreparedInstall>>>,
    title: adw::WindowTitle,
}

impl Activity {
    fn new<P>(
        parent: &P,
        title: &str,
        paths: Paths,
        sender: Sender<UiEvent>,
        slot: Rc<RefCell<Option<Rc<Activity>>>>,
    ) -> Rc<Self>
    where
        P: IsA<gtk::Window>,
    {
        let window = gtk::Window::builder()
            .title(title)
            .transient_for(parent)
            .modal(true)
            .default_width(760)
            .default_height(540)
            .build();

        let header = adw::HeaderBar::new();
        let title_widget = adw::WindowTitle::new(title, "");
        header.set_title_widget(Some(&title_widget));
        window.set_titlebar(Some(&header));

        let progress = gtk::ProgressBar::new();
        progress.set_show_text(true);
        progress.set_text(Some("Working…"));
        progress.set_pulse_step(0.05);

        let log = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .build();
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&log)
            .vexpand(true)
            .build();

        let cancel = gtk::Button::with_label("Cancel");
        set_accessible_name(&cancel, "Cancel");
        let install = gtk::Button::with_label("Install");
        install.add_css_class("suggested-action");
        install.set_visible(false);
        set_accessible_name(&install, "Install");
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        buttons.append(&cancel);
        buttons.append(&install);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(14);
        content.set_margin_start(14);
        content.set_margin_end(14);
        content.append(&progress);
        content.append(&scrolled);
        content.append(&buttons);
        window.set_child(Some(&content));

        {
            let window = window.downgrade();
            cancel.connect_clicked(move |_| {
                if let Some(window) = window.upgrade() {
                    window.close();
                }
            });
        }

        let prepared = Rc::new(RefCell::new(None));
        {
            let prepared = Rc::clone(&prepared);
            let paths = paths.clone();
            let sender = sender.clone();
            install.connect_clicked(move |button| {
                let Some(prepared) = prepared.borrow_mut().take() else {
                    return;
                };
                button.set_sensitive(false);
                spawn_execute(paths.clone(), sender.clone(), prepared);
            });
        }

        {
            let slot = Rc::clone(&slot);
            window.connect_close_request(move |_| {
                *slot.borrow_mut() = None;
                glib::Propagation::Proceed
            });
        }

        window.present();

        Rc::new(Self {
            window,
            progress,
            log,
            install,
            prepared,
            title: title_widget,
        })
    }

    fn close(&self) {
        self.window.close();
    }

    fn append(&self, text: &str) {
        let buffer = self.log.buffer();
        let mut end = buffer.end_iter();
        buffer.insert(&mut end, text);
        buffer.insert(&mut end, "\n");
    }

    fn set_download(&self, downloaded: u64, total: Option<u64>) {
        if let Some(total) = total.filter(|total| *total > 0) {
            let fraction = (downloaded as f64 / total as f64).min(1.0);
            self.progress.set_fraction(fraction);
            self.progress.set_text(Some(&format!(
                "{} / {}",
                human_size(downloaded),
                human_size(total)
            )));
        } else {
            self.progress.pulse();
            self.progress
                .set_text(Some(&format!("{} downloaded", human_size(downloaded))));
        }
    }

    fn set_prepared(&self, prepared: PreparedInstall) {
        self.title
            .set_title(&format!("Install {}", prepared.app.id));
        self.title.set_subtitle(&format!(
            "{} {}",
            prepared.plan.package.name, prepared.plan.package.evr
        ));
        self.append(&prepared.plan.to_string());
        if prepared.digest_changed {
            self.append("warning: the candidate digest differs from the previous build");
        }
        self.progress.set_fraction(1.0);
        self.progress.set_text(Some("Ready to install"));
        self.install.set_visible(true);
        self.install.set_sensitive(true);
        *self.prepared.borrow_mut() = Some(prepared);
    }
}

fn status_label(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::NotInstalled => "not installed",
        UpdateStatus::UpToDate => "up to date",
        UpdateStatus::UpdateAvailable => "update available",
        UpdateStatus::Unknown => "unknown",
    }
}

fn status_class(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::UpToDate => "success",
        UpdateStatus::UpdateAvailable => "warning",
        UpdateStatus::NotInstalled | UpdateStatus::Unknown => "dim-label",
    }
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_labels_cover_every_state() {
        assert_eq!(status_label(UpdateStatus::NotInstalled), "not installed");
        assert_eq!(status_label(UpdateStatus::UpToDate), "up to date");
        assert_eq!(
            status_label(UpdateStatus::UpdateAvailable),
            "update available"
        );
        assert_eq!(status_label(UpdateStatus::Unknown), "unknown");
    }

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(12), "12 B");
        assert_eq!(human_size(2048), "2.0 KiB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MiB");
    }
}
