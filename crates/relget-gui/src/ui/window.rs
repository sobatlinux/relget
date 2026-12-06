use std::cell::{Cell, RefCell};
use std::rc::Rc;

use async_channel::Sender;
use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;

use relget_core::dnf::PlanAction;
use relget_core::operations::AppSnapshot;
use relget_core::paths::Paths;
use relget_core::version::UpdateStatus;

use crate::ui::activity_dialog::ActivityDialog;
use crate::ui::events::{self, ProgressEvent, UiEvent};
use crate::ui::format::{aggregate_warnings, filter_matches, status_class, status_label, value_or};
use crate::ui::{add_dialog, menu, set_accessible_description, set_accessible_name};

pub fn build_ui(app: &adw::Application) {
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
        .default_width(1000)
        .default_height(720)
        .build();

    let split_view = adw::NavigationSplitView::new();
    split_view.set_min_sidebar_width(280.0);
    split_view.set_max_sidebar_width(360.0);
    split_view.set_sidebar_width_unit(adw::LengthUnit::Sp);
    split_view.set_show_content(false);

    let sidebar_header = adw::HeaderBar::new();
    sidebar_header.set_title_widget(Some(&adw::WindowTitle::new("Applications", "")));

    let add_button = gtk::Button::from_icon_name("list-add-symbolic");
    add_button.set_tooltip_text(Some("Install or track an application"));
    set_accessible_name(&add_button, "Add repository");

    let search_button = gtk::ToggleButton::new();
    search_button.set_icon_name("system-search-symbolic");
    search_button.set_tooltip_text(Some("Search applications"));
    set_accessible_name(&search_button, "Search applications");

    let spinner = gtk::Spinner::new();
    spinner.set_visible(false);
    spinner.set_valign(gtk::Align::Center);

    let menu_button = gtk::MenuButton::new();
    menu_button.set_icon_name("open-menu-symbolic");
    menu_button.set_tooltip_text(Some("Main menu"));
    menu_button.set_menu_model(Some(&menu::build_menu()));
    set_accessible_name(&menu_button, "Main menu");

    sidebar_header.pack_start(&add_button);
    sidebar_header.pack_start(&spinner);

    let header_end = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    header_end.append(&search_button);
    header_end.append(&menu_button);
    sidebar_header.pack_end(&header_end);

    let banner = adw::Banner::new("");
    banner.set_revealed(false);
    banner.set_button_label(Some("Dismiss"));

    let search_entry = gtk::SearchEntry::new();
    search_entry.set_placeholder_text(Some("Search applications"));
    search_entry.set_hexpand(true);
    let search_bar = gtk::SearchBar::builder().child(&search_entry).build();
    search_bar.set_show_close_button(true);
    search_bar.connect_entry(&search_entry);
    search_bar.set_search_mode(false);

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_activate_on_single_click(true);
    list.add_css_class("navigation-sidebar");
    list.set_margin_start(6);
    list.set_margin_end(6);

    let list_scrolled = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    list_scrolled.set_margin_top(6);
    list_scrolled.set_margin_bottom(6);

    let empty_button = gtk::Button::with_label("Install your first application");
    empty_button.add_css_class("pill");
    empty_button.add_css_class("suggested-action");
    set_accessible_name(&empty_button, "Install your first application");
    let empty_page = adw::StatusPage::builder()
        .icon_name("application-x-executable-symbolic")
        .title("No applications tracked")
        .description("Add a GitHub repository to track releases or install its RPM.")
        .child(&empty_button)
        .build();

    let no_results = adw::StatusPage::builder()
        .icon_name("system-search-symbolic")
        .title("No matching applications")
        .description("Try a different search term.")
        .build();

    let list_stack = gtk::Stack::new();
    list_stack.set_vexpand(true);
    list_stack.add_named(&list_scrolled, Some("list"));
    list_stack.add_named(&empty_page, Some("empty"));
    list_stack.add_named(&no_results, Some("no-results"));
    list_stack.set_visible_child_name("empty");

    let sidebar_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar_content.set_vexpand(true);
    sidebar_content.append(&banner);
    sidebar_content.append(&search_bar);
    sidebar_content.append(&list_stack);
    let sidebar_toolbar = adw::ToolbarView::new();
    sidebar_toolbar.add_top_bar(&sidebar_header);
    sidebar_toolbar.set_content(Some(&sidebar_content));
    let sidebar_page = adw::NavigationPage::with_tag(&sidebar_toolbar, "Applications", "sidebar");

    let detail_title = adw::WindowTitle::new("Select an application", "");
    let detail_install = gtk::Button::with_label("Install");
    detail_install.add_css_class("suggested-action");
    detail_install.set_sensitive(false);

    let detail_header = adw::HeaderBar::new();
    detail_header.set_title_widget(Some(&detail_title));
    detail_header.pack_end(&detail_install);

    let detail_rows = DetailRows::new();
    let overview = adw::PreferencesGroup::new();
    overview.set_title("Overview");
    overview.add(&detail_rows.status);
    overview.add(&detail_rows.source);
    overview.add(&detail_rows.package);
    overview.add(&detail_rows.upstream);
    overview.add(&detail_rows.installed);
    overview.add(&detail_rows.candidate);
    overview.add(&detail_rows.last_checked);

    let detail_check = action_row("Check for Updates", "view-refresh-symbolic");
    let detail_copy = action_row("Copy Source", "edit-copy-symbolic");
    let detail_stop = action_row("Stop Tracking", "edit-delete-symbolic");
    detail_stop.set_subtitle("Keep the package installed");
    let detail_remove = action_row("Remove Application", "user-trash-symbolic");
    detail_remove.set_subtitle("Uninstall and stop tracking");
    detail_remove.add_css_class("error");

    let manage = adw::PreferencesGroup::new();
    manage.set_title("Manage");
    manage.add(&detail_check);
    manage.add(&detail_copy);
    manage.add(&detail_stop);
    manage.add(&detail_remove);

    let detail_prefs = adw::PreferencesPage::new();
    detail_prefs.add(&overview);
    detail_prefs.add(&manage);

    let placeholder = adw::StatusPage::builder()
        .icon_name("application-x-executable-symbolic")
        .title("Select an application")
        .description("Choose an application from the list to see its details.")
        .build();

    let detail_stack = gtk::Stack::new();
    detail_stack.add_named(&detail_prefs, Some("detail"));
    detail_stack.add_named(&placeholder, Some("placeholder"));
    detail_stack.set_visible_child_name("placeholder");

    let detail_toolbar = adw::ToolbarView::new();
    detail_toolbar.add_top_bar(&detail_header);
    detail_toolbar.set_content(Some(&detail_stack));
    let detail_page = adw::NavigationPage::with_tag(&detail_toolbar, "Details", "detail");

    split_view.set_sidebar(Some(&sidebar_page));
    split_view.set_content(Some(&detail_page));

    if let Ok(condition) = adw::BreakpointCondition::parse("max-width: 640sp") {
        let breakpoint = adw::Breakpoint::new(condition);
        breakpoint.add_setters(&[(&split_view, "collapsed", true)]);
        window.add_breakpoint(breakpoint);
    }

    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&split_view));
    window.set_content(Some(&toast));

    let actions = Actions::new();
    actions.install(&window);

    let ui = Rc::new(App {
        window: window.clone(),
        split_view,
        list: list.clone(),
        list_stack,
        search_bar: search_bar.clone(),
        search_entry: search_entry.clone(),
        search_button: search_button.clone(),
        banner: banner.clone(),
        spinner,
        detail_title,
        detail_install: detail_install.clone(),
        detail_stack,
        detail_rows,
        toast,
        paths,
        sender: sender.clone(),
        activity: RefCell::new(None),
        apps: RefCell::new(Vec::new()),
        rows: RefCell::new(Vec::new()),
        selected_id: RefCell::new(None),
        suppress_selection: Cell::new(false),
        busy: Cell::new(false),
        generation: Cell::new(0),
        warnings: RefCell::new(Vec::new()),
        check_running: Cell::new(false),
        actions,
        detail_check,
        detail_copy,
        detail_stop,
        detail_remove,
    });

    {
        let weak = Rc::downgrade(&ui);
        add_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                add_dialog::show(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        empty_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                add_dialog::show(&ui);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        search_button.connect_toggled(move |button| {
            if let Some(ui) = weak.upgrade() {
                ui.search_bar.set_search_mode(button.is_active());
                if button.is_active() {
                    ui.search_entry.grab_focus();
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        search_bar.connect_search_mode_enabled_notify(move |bar| {
            if let Some(ui) = weak.upgrade() {
                let enabled = bar.is_search_mode();
                if ui.search_button.is_active() != enabled {
                    ui.search_button.set_active(enabled);
                }
                if enabled {
                    ui.search_entry.grab_focus();
                } else {
                    ui.search_entry.set_text("");
                }
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        search_entry.connect_search_changed(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.apply_filter();
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        list.connect_row_selected(move |_, row| {
            if let Some(ui) = weak.upgrade() {
                if ui.suppress_selection.get() {
                    return;
                }
                let id = row.and_then(|row| ui.id_for_row(row));
                ui.set_selected(id, true);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        list.connect_row_activated(move |_, row| {
            if let Some(ui) = weak.upgrade() {
                let id = ui.id_for_row(row);
                ui.set_selected(id, true);
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        detail_install.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.start_install_selected();
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        banner.connect_button_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.banner.set_revealed(false);
                ui.warnings.borrow_mut().clear();
            }
        });
    }

    ui.connect_actions();

    {
        let weak = Rc::downgrade(&ui);
        ui.detail_check.connect_activated(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.check_selected();
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.detail_copy.connect_activated(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.copy_selected_source();
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.detail_stop.connect_activated(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.stop_tracking_selected();
            }
        });
    }
    {
        let weak = Rc::downgrade(&ui);
        ui.detail_remove.connect_activated(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.confirm_remove_selected();
            }
        });
    }

    let ui_events = Rc::clone(&ui);
    glib::spawn_future_local(async move {
        while let Ok(event) = receiver.recv().await {
            ui_events.handle_event(event);
        }
    });

    events::spawn_list(ui.paths.clone(), ui.sender.clone());
    window.present();
}

struct Actions {
    add: gio::SimpleAction,
    search: gio::SimpleAction,
    check_all: gio::SimpleAction,
    shortcuts: gio::SimpleAction,
    about: gio::SimpleAction,
    check_selected: gio::SimpleAction,
    copy_source: gio::SimpleAction,
    remove_selected: gio::SimpleAction,
}

impl Actions {
    fn new() -> Self {
        let add = gio::SimpleAction::new("add", None);
        let search = gio::SimpleAction::new("search", None);
        let check_all = gio::SimpleAction::new("check-all", None);
        let shortcuts = gio::SimpleAction::new("shortcuts", None);
        let about = gio::SimpleAction::new("about", None);
        let check_selected = gio::SimpleAction::new("check-selected", None);
        let copy_source = gio::SimpleAction::new("copy-source", None);
        let remove_selected = gio::SimpleAction::new("remove-selected", None);

        check_all.set_enabled(false);
        check_selected.set_enabled(false);
        copy_source.set_enabled(false);
        remove_selected.set_enabled(false);

        Self {
            add,
            search,
            check_all,
            shortcuts,
            about,
            check_selected,
            copy_source,
            remove_selected,
        }
    }

    fn install(&self, window: &adw::ApplicationWindow) {
        let group = gio::SimpleActionGroup::new();
        group.add_action(&self.add);
        group.add_action(&self.search);
        group.add_action(&self.check_all);
        group.add_action(&self.shortcuts);
        group.add_action(&self.about);
        group.add_action(&self.check_selected);
        group.add_action(&self.copy_source);
        group.add_action(&self.remove_selected);
        window.insert_action_group("win", Some(&group));
    }
}

struct DetailRows {
    status: adw::ActionRow,
    source: adw::ActionRow,
    package: adw::ActionRow,
    upstream: adw::ActionRow,
    installed: adw::ActionRow,
    candidate: adw::ActionRow,
    last_checked: adw::ActionRow,
}

impl DetailRows {
    fn new() -> Self {
        Self {
            status: field_row("Status"),
            source: field_row("Source"),
            package: field_row("Package"),
            upstream: field_row("Upstream Version"),
            installed: field_row("Installed Version"),
            candidate: field_row("Candidate Version"),
            last_checked: field_row("Last Checked"),
        }
    }
}

struct RowEntry {
    id: String,
    search_text: String,
    row: adw::ActionRow,
}

pub struct App {
    pub(crate) window: adw::ApplicationWindow,
    split_view: adw::NavigationSplitView,
    list: gtk::ListBox,
    list_stack: gtk::Stack,
    search_bar: gtk::SearchBar,
    search_entry: gtk::SearchEntry,
    search_button: gtk::ToggleButton,
    banner: adw::Banner,
    spinner: gtk::Spinner,
    detail_title: adw::WindowTitle,
    detail_install: gtk::Button,
    detail_stack: gtk::Stack,
    detail_rows: DetailRows,
    toast: adw::ToastOverlay,
    pub(crate) paths: Paths,
    pub(crate) sender: Sender<UiEvent>,
    activity: RefCell<Option<Rc<ActivityDialog>>>,
    apps: RefCell<Vec<AppSnapshot>>,
    rows: RefCell<Vec<RowEntry>>,
    selected_id: RefCell<Option<String>>,
    suppress_selection: Cell<bool>,
    busy: Cell<bool>,
    generation: Cell<u64>,
    warnings: RefCell<Vec<String>>,
    check_running: Cell<bool>,
    actions: Actions,
    detail_check: adw::ActionRow,
    detail_copy: adw::ActionRow,
    detail_stop: adw::ActionRow,
    detail_remove: adw::ActionRow,
}

impl App {
    fn connect_actions(self: &Rc<Self>) {
        {
            let ui = Rc::clone(self);
            self.actions.add.connect_activate(move |_, _| {
                add_dialog::show(&ui);
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.search.connect_activate(move |_, _| {
                ui.open_search();
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.check_all.connect_activate(move |_, _| {
                ui.check_all();
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.shortcuts.connect_activate(move |_, _| {
                menu::show_shortcuts(&ui.window);
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.about.connect_activate(move |_, _| {
                menu::show_about(&ui.window);
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.check_selected.connect_activate(move |_, _| {
                ui.check_selected();
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.copy_source.connect_activate(move |_, _| {
                ui.copy_selected_source();
            });
        }
        {
            let ui = Rc::clone(self);
            self.actions.remove_selected.connect_activate(move |_, _| {
                ui.confirm_remove_selected();
            });
        }
    }

    fn open_search(&self) {
        if self.split_view.is_collapsed() {
            self.split_view.set_show_content(false);
        }
        self.search_bar.set_search_mode(true);
        self.search_entry.grab_focus();
    }

    fn copy_selected_source(&self) {
        let Some(snapshot) = self.selected_snapshot() else {
            return;
        };
        let text = format!(
            "{}:{}",
            snapshot.app.source.kind(),
            snapshot.app.source.slug()
        );
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(&text);
            self.toast("Source copied");
        }
    }

    fn check_all(&self) {
        if self.busy.get() || self.check_running.get() || self.apps.borrow().is_empty() {
            return;
        }
        self.start_checking();
        self.toast("Checking applications…");
        events::spawn_check(self.paths.clone(), self.sender.clone(), None);
    }

    fn check_selected(&self) {
        let Some(id) = self.selected_id.borrow().clone() else {
            return;
        };
        if self.busy.get() || self.check_running.get() {
            return;
        }
        self.start_checking();
        self.toast(&format!("Checking {id}…"));
        events::spawn_check(self.paths.clone(), self.sender.clone(), Some(id));
    }

    fn start_checking(&self) {
        self.check_running.set(true);
        self.spinner.set_visible(true);
        self.spinner.start();
        self.update_actions();
    }

    fn stop_checking(&self) {
        self.check_running.set(false);
        self.spinner.stop();
        self.spinner.set_visible(false);
        self.update_actions();
    }

    fn start_install_selected(self: &Rc<Self>) {
        let Some(snapshot) = self.selected_snapshot() else {
            return;
        };
        if snapshot.status == UpdateStatus::UpToDate {
            return;
        }
        self.start_install_for(snapshot.app.id, false);
    }

    fn start_install_for(self: &Rc<Self>, app_id: String, created: bool) {
        if self.busy.get() || self.check_running.get() {
            return;
        }

        let generation = self.next_generation();
        self.busy.set(true);
        self.update_actions();

        let activity = ActivityDialog::start_install(
            &self.window,
            self.paths.clone(),
            self.sender.clone(),
            app_id.clone(),
            generation,
            created,
            Rc::downgrade(self),
        );
        *self.activity.borrow_mut() = Some(activity);
        events::spawn_prepare(
            self.paths.clone(),
            self.sender.clone(),
            app_id,
            generation,
            created,
        );
    }

    pub(crate) fn install_from_add(
        self: &Rc<Self>,
        app_id: String,
        created: bool,
        note: Option<String>,
    ) {
        self.selected_id.replace(Some(app_id.clone()));
        if let Some(note) = note {
            self.toast(&note);
        }
        self.refresh_list();
        self.start_install_for(app_id, created);
    }

    pub(crate) fn track_from_add(&self, app_id: String, note: Option<String>) {
        self.selected_id.replace(Some(app_id));
        if let Some(note) = note {
            self.toast(&note);
        }
        self.refresh_list();
    }

    fn stop_tracking_selected(self: &Rc<Self>) {
        if self.busy.get() {
            return;
        }
        let Some(snapshot) = self.selected_snapshot() else {
            return;
        };
        let app_id = snapshot.app.id.clone();
        let app_id_for_dialog = app_id.clone();
        let app_id_for_untrack = app_id.clone();
        let weak = Rc::downgrade(self);
        confirm_stop_tracking(&self.window, &app_id_for_dialog, move || {
            if let Some(ui) = weak.upgrade() {
                events::spawn_untrack(
                    ui.paths.clone(),
                    ui.sender.clone(),
                    app_id_for_untrack.clone(),
                );
            }
        });
    }

    fn confirm_remove_selected(self: &Rc<Self>) {
        if self.busy.get() || self.check_running.get() {
            return;
        }
        let Some(snapshot) = self.selected_snapshot() else {
            return;
        };
        let Some(package) = snapshot.app.package_name.clone() else {
            self.show_error(
                "Cannot remove",
                "No package is recorded for this application.",
            );
            return;
        };

        let app_id = snapshot.app.id.clone();
        let package_for_dialog = package.clone();
        let package_for_remove = package.clone();
        let weak = Rc::downgrade(self);
        confirm_remove(&self.window, &package_for_dialog, move || {
            if let Some(ui) = weak.upgrade() {
                ui.start_remove(app_id.clone(), package_for_remove.clone());
            }
        });
    }

    fn start_remove(self: &Rc<Self>, app_id: String, package: String) {
        if self.busy.get() {
            return;
        }

        let generation = self.next_generation();
        self.busy.set(true);
        self.update_actions();

        let activity = ActivityDialog::start_remove(
            &self.window,
            self.paths.clone(),
            self.sender.clone(),
            package,
            generation,
            Rc::downgrade(self),
        );
        *self.activity.borrow_mut() = Some(activity);
        events::spawn_remove(self.paths.clone(), self.sender.clone(), app_id, generation);
    }

    fn next_generation(&self) -> u64 {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        generation
    }

    pub(crate) fn toast(&self, message: &str) {
        self.toast.add_toast(adw::Toast::new(message));
    }

    pub(crate) fn refresh_list(&self) {
        events::spawn_list(self.paths.clone(), self.sender.clone());
    }

    pub(crate) fn activity_closed(&self, generation: u64) {
        let mut slot = self.activity.borrow_mut();
        let matches = slot
            .as_ref()
            .is_some_and(|activity| activity.generation() == generation);
        if !matches {
            return;
        }
        let (created, app_id) = slot
            .as_ref()
            .map(|activity| (activity.created_source(), activity.app_id().to_owned()))
            .unwrap_or((false, String::new()));
        slot.take();
        drop(slot);
        self.busy.set(false);
        self.generation.set(self.generation.get() + 1);
        self.update_actions();
        if created {
            events::spawn_untrack(self.paths.clone(), self.sender.clone(), app_id);
        } else {
            self.refresh_list();
        }
    }

    fn handle_event(&self, event: UiEvent) {
        match event {
            UiEvent::List(list) => self.render_list(list),
            UiEvent::Checked { list, warnings } => {
                self.stop_checking();
                self.render_list(list);
                for warning in warnings {
                    self.push_warning(warning);
                }
                self.toast("Check complete");
            }
            UiEvent::Prepared {
                generation,
                created,
                prepared,
            } => {
                if generation != self.generation.get() {
                    return;
                }
                if prepared.plan.action == PlanAction::UpToDate {
                    self.finish_activity();
                    if created {
                        self.toast(&format!(
                            "{} is already up to date; no longer tracking it",
                            prepared.app.id
                        ));
                    } else {
                        self.toast(&format!("{} is already up to date", prepared.app.id));
                    }
                    self.refresh_list();
                    return;
                }
                if let Some(activity) = self.activity.borrow().as_ref() {
                    activity.set_prepared(*prepared);
                }
            }
            UiEvent::Progress { generation, event } => {
                if generation != self.generation.get() {
                    return;
                }
                if let Some(activity) = self.activity.borrow().as_ref() {
                    match event {
                        ProgressEvent::Download { downloaded, total } => {
                            activity.set_download(downloaded, total);
                        }
                        ProgressEvent::Transaction(line) => activity.append_log(&line),
                    }
                }
            }
            UiEvent::Installed { generation, evr } => {
                if generation != self.generation.get() {
                    return;
                }
                self.finish_activity();
                self.toast(&format!("Installed {evr}"));
                self.refresh_list();
            }
            UiEvent::Removed {
                generation,
                package,
            } => {
                if generation != self.generation.get() {
                    return;
                }
                self.finish_activity();
                self.toast(&format!("Removed {package}"));
                self.refresh_list();
            }
            UiEvent::Error {
                generation,
                message,
            } => {
                if let Some(generation) = generation {
                    if generation != self.generation.get() {
                        return;
                    }
                    self.finish_activity();
                    self.refresh_list();
                }
                self.stop_checking();
                self.show_error("Operation failed", &message);
            }
        }
    }

    fn finish_activity(&self) {
        let activity = self.activity.borrow_mut().take();
        if let Some(activity) = activity {
            activity.force_close();
        }
        self.busy.set(false);
        self.generation.set(self.generation.get() + 1);
        self.update_actions();
    }

    fn render_list(&self, snapshots: Vec<AppSnapshot>) {
        let previous = self.selected_id.borrow().clone();

        self.suppress_selection.set(true);
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        self.rows.borrow_mut().clear();

        let mut rows = Vec::new();
        for snapshot in &snapshots {
            let upstream = value_or(snapshot.app.upstream_version.as_deref(), "unknown");
            let installed = value_or(snapshot.installed_version.as_deref(), "not installed");
            let subtitle = format!("upstream {upstream} · installed {installed}");

            let row = adw::ActionRow::builder()
                .title(snapshot.app.source.slug())
                .subtitle(&subtitle)
                .build();
            row.set_activatable(true);
            row.set_subtitle_lines(1);

            let status = gtk::Label::new(Some(status_label(snapshot.status)));
            status.add_css_class(status_class(snapshot.status));
            row.add_suffix(&status);

            self.list.append(&row);
            set_accessible_name(&row, &snapshot.app.source.slug());
            set_accessible_description(&row, &snapshot.app.id);

            let search_text = format!(
                "{} {} {} {}",
                snapshot.app.id,
                snapshot.app.source.slug(),
                snapshot.app.package_name.as_deref().unwrap_or(""),
                snapshot.app.upstream_version.as_deref().unwrap_or("")
            );

            rows.push(RowEntry {
                id: snapshot.app.id.clone(),
                search_text,
                row,
            });
        }

        *self.rows.borrow_mut() = rows;
        *self.apps.borrow_mut() = snapshots;
        self.apply_filter();

        let visible: Vec<String> = self
            .rows
            .borrow()
            .iter()
            .filter(|entry| entry.row.is_visible())
            .map(|entry| entry.id.clone())
            .collect();
        let target = previous
            .filter(|id| visible.iter().any(|visible| visible == id))
            .or_else(|| visible.first().cloned());

        if let Some(target) = target.as_deref() {
            self.select_row_by_id(target);
        } else {
            self.list.unselect_all();
        }

        self.suppress_selection.set(false);
        self.set_selected(target, false);
    }

    fn select_row_by_id(&self, id: &str) {
        let row = self
            .rows
            .borrow()
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.row.clone());
        if let Some(row) = row {
            self.list.select_row(Some(&row));
        }
    }

    fn id_for_row(&self, row: &gtk::ListBoxRow) -> Option<String> {
        self.rows
            .borrow()
            .iter()
            .find(|entry| entry.row.upcast_ref::<gtk::ListBoxRow>() == row)
            .map(|entry| entry.id.clone())
    }

    fn apply_filter(&self) {
        let query = self.search_entry.text().to_string();
        let apps_empty = self.apps.borrow().is_empty();
        let mut visible = 0;

        for entry in self.rows.borrow().iter() {
            let show = filter_matches(&entry.search_text, &query);
            entry.row.set_visible(show);
            if show {
                visible += 1;
            }
        }

        if apps_empty {
            self.list_stack.set_visible_child_name("empty");
        } else if !query.trim().is_empty() && visible == 0 {
            self.list_stack.set_visible_child_name("no-results");
        } else {
            self.list_stack.set_visible_child_name("list");
        }
    }

    fn set_selected(&self, id: Option<String>, navigate: bool) {
        let id = id.filter(|id| self.apps.borrow().iter().any(|app| &app.app.id == id));
        self.selected_id.replace(id.clone());

        match id {
            Some(id) => {
                if let Some(snapshot) = self
                    .apps
                    .borrow()
                    .iter()
                    .find(|snapshot| snapshot.app.id == id)
                    .cloned()
                {
                    self.render_detail(&snapshot);
                    if navigate && self.split_view.is_collapsed() {
                        self.split_view.set_show_content(true);
                    }
                }
            }
            None => self.clear_detail(),
        }

        self.update_actions();
    }

    fn selected_snapshot(&self) -> Option<AppSnapshot> {
        let id = self.selected_id.borrow().clone()?;
        self.apps
            .borrow()
            .iter()
            .find(|snapshot| snapshot.app.id == id)
            .cloned()
    }

    fn render_detail(&self, snapshot: &AppSnapshot) {
        self.detail_title.set_title(&snapshot.app.id);
        self.detail_title
            .set_subtitle(status_label(snapshot.status));

        self.detail_rows
            .status
            .set_subtitle(status_label(snapshot.status));
        self.detail_rows.source.set_subtitle(&format!(
            "{}:{}",
            snapshot.app.source.kind(),
            snapshot.app.source.slug()
        ));
        self.detail_rows
            .package
            .set_subtitle(value_or(snapshot.app.package_name.as_deref(), "unknown"));
        self.detail_rows.upstream.set_subtitle(value_or(
            snapshot.app.upstream_version.as_deref(),
            "unknown",
        ));
        self.detail_rows.installed.set_subtitle(value_or(
            snapshot.installed_version.as_deref(),
            "not installed",
        ));
        self.detail_rows
            .candidate
            .set_subtitle(value_or(snapshot.app.candidate_evr.as_deref(), "unknown"));
        self.detail_rows
            .last_checked
            .set_subtitle(value_or(snapshot.app.last_checked_at.as_deref(), "unknown"));

        let (label, sensitive) = match snapshot.status {
            UpdateStatus::UpdateAvailable => ("Update", true),
            UpdateStatus::UpToDate => ("Up to date", false),
            UpdateStatus::NotInstalled | UpdateStatus::Unknown => ("Install", true),
        };
        self.detail_install.set_label(label);
        self.detail_install
            .set_sensitive(sensitive && !self.busy.get() && !self.check_running.get());
        self.detail_stack.set_visible_child_name("detail");
    }

    fn clear_detail(&self) {
        self.detail_title.set_title("Select an application");
        self.detail_title.set_subtitle("");
        self.detail_install.set_label("Install");
        self.detail_install.set_sensitive(false);
        self.detail_stack.set_visible_child_name("placeholder");
    }

    fn update_actions(&self) {
        let has_selection = self.selected_id.borrow().is_some();
        let has_apps = !self.apps.borrow().is_empty();
        let busy = self.busy.get();
        let checking = self.check_running.get();
        let can_remove = self
            .selected_snapshot()
            .and_then(|snapshot| snapshot.app.package_name)
            .is_some();

        self.actions.add.set_enabled(!busy);
        self.actions.search.set_enabled(has_apps);
        self.actions
            .check_all
            .set_enabled(has_apps && !busy && !checking);
        self.actions
            .check_selected
            .set_enabled(has_selection && !busy && !checking);
        self.actions.copy_source.set_enabled(has_selection);
        self.actions
            .remove_selected
            .set_enabled(has_selection && can_remove && !busy);
        self.detail_check
            .set_sensitive(has_selection && !busy && !checking);
        self.detail_copy.set_sensitive(has_selection);
        self.detail_stop.set_sensitive(has_selection && !busy);
        self.detail_remove
            .set_sensitive(has_selection && can_remove && !busy);

        if let Some(snapshot) = self.selected_snapshot() {
            self.detail_install
                .set_sensitive(snapshot.status != UpdateStatus::UpToDate && !busy && !checking);
        } else {
            self.detail_install.set_sensitive(false);
        }
    }

    fn push_warning(&self, warning: String) {
        let mut warnings = self.warnings.borrow_mut();
        warnings.push(warning);
        if let Some(text) = aggregate_warnings(&warnings) {
            self.banner.set_title(&text);
            self.banner.set_revealed(true);
        }
    }

    fn show_error(&self, title: &str, message: &str) {
        let dialog = adw::AlertDialog::new(Some(title), Some(message));
        dialog.add_response("close", "Close");
        dialog.set_default_response(Some("close"));
        dialog.set_close_response("close");
        dialog.choose(Some(&self.window), None::<&gio::Cancellable>, |_| {});
    }
}

fn field_row(title: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).build();
    row.set_subtitle_lines(2);
    row.set_subtitle_selectable(true);
    row
}

fn action_row(title: &str, icon_name: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).build();
    row.set_activatable(true);
    let icon = gtk::Image::from_icon_name(icon_name);
    row.add_prefix(&icon);
    row
}

fn confirm_stop_tracking<P, F>(parent: &P, app_id: &str, on_confirm: F)
where
    P: IsA<gtk::Widget>,
    F: FnOnce() + 'static,
{
    let dialog = adw::AlertDialog::new(
        Some("Stop tracking?"),
        Some(&format!(
            "Stop following releases for {app_id}? The installed package will remain."
        )),
    );
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("stop", "Stop Tracking");
    dialog.set_response_appearance("stop", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let callback = RefCell::new(Some(on_confirm));
    dialog.choose(Some(parent), None::<&gio::Cancellable>, move |response| {
        if response.as_str() == "stop" {
            if let Some(callback) = callback.borrow_mut().take() {
                callback();
            }
        }
    });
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
    dialog.choose(Some(parent), None::<&gio::Cancellable>, move |response| {
        if response.as_str() == "remove" {
            if let Some(callback) = callback.borrow_mut().take() {
                callback();
            }
        }
    });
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
