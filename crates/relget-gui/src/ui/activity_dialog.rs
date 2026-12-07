use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use async_channel::Sender;
use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;

use relget_core::operations::PreparedInstall;
use relget_core::paths::Paths;

use crate::ui::events::{self, UiEvent};
use crate::ui::format::{cache_label, checksum_label, plan_action_label, signature_label};
use crate::ui::set_accessible_name;
use crate::ui::window::App;

pub struct ActivityDialog {
    dialog: adw::Dialog,
    title: adw::WindowTitle,
    progress: gtk::ProgressBar,
    spinner: gtk::Spinner,
    step: gtk::Label,
    authorization_hint: gtk::Label,
    started: Cell<bool>,
    install: gtk::Button,
    cancel: gtk::Button,
    prepared: RefCell<Option<PreparedInstall>>,
    generation: u64,
    app_id: String,
    created_source: bool,
    removing: bool,
    paths: Paths,
    sender: Sender<UiEvent>,
    action_row: adw::ActionRow,
    package_row: adw::ActionRow,
    evr_row: adw::ActionRow,
    arch_row: adw::ActionRow,
    asset_row: adw::ActionRow,
    cache_row: adw::ActionRow,
    checksum_row: adw::ActionRow,
    signature_row: adw::ActionRow,
    warnings_row: adw::ActionRow,
    preview_row: adw::ExpanderRow,
    preview_label: gtk::Label,
    log_row: adw::ExpanderRow,
    log_view: gtk::TextView,
    details_group: adw::PreferencesGroup,
}

impl ActivityDialog {
    pub fn start_install(
        parent: &impl IsA<gtk::Widget>,
        paths: Paths,
        sender: Sender<UiEvent>,
        app_id: String,
        generation: u64,
        created_source: bool,
        app: Weak<App>,
    ) -> Rc<Self> {
        let this = Self::build(
            format!("Installing {app_id}"),
            "Preparing…",
            true,
            app_id,
            created_source,
            false,
            paths,
            sender,
            generation,
            app,
        );
        this.dialog.present(Some(parent));
        this
    }

    pub fn start_remove(
        parent: &impl IsA<gtk::Widget>,
        paths: Paths,
        sender: Sender<UiEvent>,
        package: String,
        generation: u64,
        app: Weak<App>,
    ) -> Rc<Self> {
        let this = Self::build(
            format!("Removing {package}"),
            "Removing…",
            false,
            String::new(),
            false,
            true,
            paths,
            sender,
            generation,
            app,
        );
        this.install.set_visible(false);
        this.cancel.set_sensitive(false);
        this.step.set_text("Waiting for system authorization…");
        this.title.set_subtitle("Waiting for system authorization…");
        this.authorization_hint.set_visible(true);
        this.dialog.present(Some(parent));
        this
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        title_text: String,
        initial_step: &str,
        can_close: bool,
        app_id: String,
        created_source: bool,
        removing: bool,
        paths: Paths,
        sender: Sender<UiEvent>,
        generation: u64,
        app: Weak<App>,
    ) -> Rc<Self> {
        let page = adw::PreferencesPage::new();

        let spinner = gtk::Spinner::new();
        spinner.start();
        spinner.set_visible(true);
        spinner.set_valign(gtk::Align::Center);

        let step = gtk::Label::new(Some(initial_step));
        step.set_xalign(0.5);
        step.set_justify(gtk::Justification::Center);
        step.set_wrap(true);
        step.add_css_class("dim-label");

        let step_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        step_box.set_halign(gtk::Align::Center);
        step_box.append(&spinner);
        step_box.append(&step);

        let authorization_hint = gtk::Label::new(Some(
            "A system authorization prompt may appear. relget never sees your password.",
        ));
        authorization_hint.set_xalign(0.5);
        authorization_hint.set_justify(gtk::Justification::Center);
        authorization_hint.set_wrap(true);
        authorization_hint.add_css_class("dim-label");
        authorization_hint.set_visible(false);

        let progress = gtk::ProgressBar::new();
        progress.set_show_text(true);
        progress.set_text(Some("Working…"));
        progress.set_pulse_step(0.05);
        progress.set_visible(false);

        let progress_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        progress_box.set_margin_top(12);
        progress_box.set_margin_bottom(12);
        progress_box.set_margin_start(12);
        progress_box.set_margin_end(12);
        progress_box.append(&step_box);
        progress_box.append(&authorization_hint);
        progress_box.append(&progress);

        let progress_group = adw::PreferencesGroup::new();
        progress_group.add(&progress_box);
        page.add(&progress_group);

        let action_row = field_row("Action");
        let package_row = field_row("Package");
        let evr_row = field_row("EVR");
        let arch_row = field_row("Architecture");
        let asset_row = field_row("Asset");
        let cache_row = field_row("Download");
        let checksum_row = field_row("Checksum");
        let signature_row = field_row("Signature");
        let warnings_row = field_row("Warnings");
        warnings_row.set_visible(false);

        let package_group = adw::PreferencesGroup::new();
        package_group.set_title("Package");
        package_group.add(&action_row);
        package_group.add(&package_row);
        package_group.add(&evr_row);
        package_group.add(&arch_row);
        package_group.add(&asset_row);
        package_group.add(&cache_row);
        package_group.add(&checksum_row);
        package_group.add(&signature_row);
        package_group.add(&warnings_row);
        package_group.set_visible(!removing);
        page.add(&package_group);

        let preview_label = gtk::Label::new(None);
        preview_label.set_wrap(true);
        preview_label.set_xalign(0.0);
        preview_label.set_selectable(true);
        preview_label.add_css_class("monospace");
        preview_label.set_margin_top(6);
        preview_label.set_margin_bottom(6);
        preview_label.set_margin_start(12);
        preview_label.set_margin_end(12);

        let preview_row = adw::ExpanderRow::builder()
            .title("Transaction Preview")
            .build();
        preview_row.set_subtitle("dnf5 preview");
        preview_row.add_row(&preview_label);
        preview_row.set_visible(false);

        let log_view = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .build();
        let log_scroll = gtk::ScrolledWindow::builder()
            .child(&log_view)
            .min_content_height(180)
            .build();
        let log_row = adw::ExpanderRow::builder().title("Log").build();
        log_row.set_subtitle("dnf5 output");
        log_row.add_row(&log_scroll);
        log_row.set_visible(false);

        let details_group = adw::PreferencesGroup::new();
        details_group.set_title("Details");
        details_group.add(&preview_row);
        details_group.add(&log_row);
        details_group.set_visible(false);
        page.add(&details_group);

        let cancel = gtk::Button::with_label("Cancel");
        set_accessible_name(&cancel, "Cancel");
        let install = gtk::Button::with_label("Install");
        install.add_css_class("suggested-action");
        install.set_visible(false);
        set_accessible_name(&install, "Install");

        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bottom.set_halign(gtk::Align::End);
        bottom.set_margin_top(12);
        bottom.set_margin_bottom(12);
        bottom.set_margin_start(12);
        bottom.set_margin_end(12);
        bottom.append(&cancel);
        bottom.append(&install);

        let title = adw::WindowTitle::new(&title_text, initial_step);
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.add_bottom_bar(&bottom);
        toolbar.set_content(Some(&page));

        let dialog = adw::Dialog::builder()
            .title(&title_text)
            .content_width(640)
            .content_height(540)
            .follows_content_size(false)
            .child(&toolbar)
            .build();
        dialog.set_can_close(can_close);

        let this = Rc::new(Self {
            dialog,
            title,
            progress,
            spinner,
            step,
            authorization_hint,
            started: Cell::new(false),
            install,
            cancel,
            prepared: RefCell::new(None),
            generation,
            app_id,
            created_source,
            removing,
            paths,
            sender,
            action_row,
            package_row,
            evr_row,
            arch_row,
            asset_row,
            cache_row,
            checksum_row,
            signature_row,
            warnings_row,
            preview_row,
            preview_label,
            log_row,
            log_view,
            details_group,
        });

        this.connect_handlers(app);
        this
    }

    fn connect_handlers(self: &Rc<Self>, app: Weak<App>) {
        {
            let this = Rc::clone(self);
            self.install.connect_clicked(move |button| {
                let Some(prepared) = this.prepared.borrow_mut().take() else {
                    return;
                };
                button.set_sensitive(false);
                this.set_executing();
                events::spawn_execute(
                    this.paths.clone(),
                    this.sender.clone(),
                    prepared,
                    this.generation,
                    this.created_source,
                );
            });
        }
        {
            let dialog = self.dialog.downgrade();
            self.cancel.connect_clicked(move |_| {
                if let Some(dialog) = dialog.upgrade() {
                    dialog.close();
                }
            });
        }
        {
            let generation = self.generation;
            self.dialog.connect_closed(move |_| {
                if let Some(app) = app.upgrade() {
                    app.activity_closed(generation);
                }
            });
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    pub fn created_source(&self) -> bool {
        self.created_source
    }

    pub fn set_prepared(&self, prepared: PreparedInstall) {
        let plan = &prepared.plan;
        self.title
            .set_subtitle(&format!("{} {}", plan.package.name, plan.package.evr));
        self.step.set_text("Ready to install");
        self.authorization_hint.set_visible(false);
        self.progress.set_visible(true);
        self.progress.set_fraction(1.0);
        self.progress.set_text(Some("100%"));
        self.spinner.stop();
        self.spinner.set_visible(false);

        self.action_row.set_subtitle(plan_action_label(plan.action));
        self.package_row.set_subtitle(&plan.package.name);
        self.evr_row.set_subtitle(&plan.package.evr.to_string());
        self.arch_row.set_subtitle(&plan.package.arch);
        self.asset_row.set_subtitle(&prepared.asset_name);
        self.cache_row
            .set_subtitle(cache_label(prepared.used_cache));

        self.checksum_row
            .set_subtitle(checksum_label(plan.verification.checksum_matches));
        self.checksum_row.remove_css_class("success");
        self.checksum_row.remove_css_class("error");
        match plan.verification.checksum_matches {
            Some(true) => self.checksum_row.add_css_class("success"),
            Some(false) => self.checksum_row.add_css_class("error"),
            None => {}
        }

        self.signature_row
            .set_subtitle(&signature_label(&plan.verification.signature));

        let mut warnings = plan.verification.warnings();
        if prepared.digest_changed {
            warnings.push("the candidate digest differs from the previous build".into());
        }
        self.warnings_row.set_visible(!warnings.is_empty());
        self.warnings_row.set_subtitle(&warnings.join("; "));

        let preview = if plan.preview.is_empty() {
            "No transaction preview was produced."
        } else {
            plan.preview.as_str()
        };
        self.preview_label.set_text(preview);
        self.preview_row.set_visible(true);
        self.details_group.set_visible(true);

        self.install.set_visible(true);
        self.install.set_sensitive(true);
        self.cancel.set_sensitive(true);
        self.dialog.set_default_widget(Some(&self.install));
        self.prepared.replace(Some(prepared));
    }

    pub fn set_download(&self, downloaded: u64, total: Option<u64>) {
        self.spinner.stop();
        self.spinner.set_visible(false);
        self.authorization_hint.set_visible(false);
        self.progress.set_visible(true);
        self.step.set_text("Downloading…");

        if let Some(total) = total.filter(|total| *total > 0) {
            let fraction = (downloaded as f64 / total as f64).min(1.0);
            self.progress.set_fraction(fraction);
            self.progress.set_text(Some(&format!(
                "{} / {}",
                crate::ui::format::human_size(downloaded),
                crate::ui::format::human_size(total)
            )));
        } else {
            self.progress.pulse();
            self.progress.set_text(Some(&format!(
                "{} downloaded",
                crate::ui::format::human_size(downloaded)
            )));
        }
    }

    pub fn append_log(&self, line: &str) {
        if !line.trim().is_empty() && !self.started.get() {
            self.started.set(true);
            let label = if self.removing {
                "Removing…"
            } else {
                "Installing…"
            };
            self.step.set_text(label);
            self.title.set_subtitle(label);
            self.authorization_hint.set_visible(false);
        }
        self.log_row.set_visible(true);
        self.details_group.set_visible(true);
        let buffer = self.log_view.buffer();
        let mut end = buffer.end_iter();
        buffer.insert(&mut end, line);
        buffer.insert(&mut end, "\n");
        let end = buffer.end_iter();
        buffer.place_cursor(&end);
        self.log_view
            .scroll_to_mark(&buffer.get_insert(), 0.0, true, 0.0, 0.0);
    }

    fn set_executing(&self) {
        self.dialog.set_can_close(false);
        self.cancel.set_sensitive(false);
        self.install.set_sensitive(false);
        self.install.set_visible(false);
        self.dialog.set_default_widget(None::<&gtk::Widget>);
        self.started.set(false);
        self.spinner.start();
        self.spinner.set_visible(true);
        self.authorization_hint.set_visible(true);
        self.step.set_text("Waiting for system authorization…");
        self.title.set_subtitle("Waiting for system authorization…");
        self.progress.set_visible(false);
        self.progress.set_text(Some("Installing…"));
        self.log_row.set_expanded(true);
    }

    pub fn force_close(&self) {
        self.dialog.force_close();
    }
}

fn field_row(title: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).build();
    row.set_subtitle_lines(2);
    row.set_subtitle_selectable(true);
    row
}
