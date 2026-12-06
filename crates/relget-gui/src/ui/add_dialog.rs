use std::rc::Rc;

use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;

use relget_core::dnf::Escalation;
use relget_core::domain::{SelectionPolicy, TrackedApp};
use relget_core::error::Result;
use relget_core::operations::Operations;

use crate::ui::set_accessible_name;
use crate::ui::window::App;

pub fn show(app: &Rc<App>) {
    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::new();
    group.set_title("GitHub Source");

    let source = adw::EntryRow::new();
    source.set_title("GitHub Repository");
    source.set_tooltip_text(Some("Use owner/repo or github:owner/repo"));
    set_accessible_name(&source, "GitHub repository");

    let asset = adw::EntryRow::new();
    asset.set_title("Asset Override");
    set_accessible_name(&asset, "Asset override");

    let prerelease = adw::SwitchRow::new();
    prerelease.set_title("Allow Prereleases");
    set_accessible_name(&prerelease, "Allow prereleases");

    group.add(&source);
    group.add(&asset);
    group.add(&prerelease);
    page.add(&group);

    let banner = adw::Banner::new("");
    banner.set_revealed(false);
    banner.set_button_label(Some("Dismiss"));
    {
        let dismiss_banner = banner.clone();
        banner.connect_button_clicked(move |_| dismiss_banner.set_revealed(false));
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_size_request(520, -1);
    content.append(&banner);
    content.append(&page);

    let cancel = gtk::Button::with_label("Cancel");
    set_accessible_name(&cancel, "Cancel");
    let add = gtk::Button::with_label("Add");
    add.add_css_class("suggested-action");
    set_accessible_name(&add, "Add");

    let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bottom.set_halign(gtk::Align::End);
    bottom.set_margin_top(12);
    bottom.set_margin_bottom(12);
    bottom.set_margin_start(12);
    bottom.set_margin_end(12);
    bottom.append(&cancel);
    bottom.append(&add);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new("Add Application", "")));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.add_bottom_bar(&bottom);
    toolbar.set_content(Some(&content));

    let dialog = adw::Dialog::builder()
        .title("Add Application")
        .content_width(560)
        .follows_content_size(true)
        .child(&toolbar)
        .build();

    {
        let dialog = dialog.downgrade();
        cancel.connect_clicked(move |_| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
        });
    }

    {
        let add = add.downgrade();
        source.connect_entry_activated(move |_| {
            if let Some(add) = add.upgrade() {
                add.emit_clicked();
            }
        });
    }

    source.connect_changed(|row| row.remove_css_class("error"));

    {
        let paths = app.paths.clone();
        let dialog = dialog.downgrade();
        let app = Rc::downgrade(app);
        let banner = banner.clone();
        let source_row = source.clone();
        add.connect_clicked(move |_| {
            let source_text = source.text().to_string();
            let asset_text = asset.text().trim().to_owned();
            let policy = SelectionPolicy {
                prereleases: prerelease.is_active(),
                asset_override: (!asset_text.is_empty()).then_some(asset_text),
                ..SelectionPolicy::default()
            };

            let result = (|| -> Result<TrackedApp> {
                let mut operations = Operations::open(paths.clone(), Escalation::Pkexec)?;
                operations.add_source(&source_text, policy)
            })();

            match result {
                Ok(new_app) => {
                    if let Some(dialog) = dialog.upgrade() {
                        dialog.close();
                    }
                    if let Some(app) = app.upgrade() {
                        app.toast(&format!("Added {}", new_app.id));
                        app.select_after_refresh(new_app.id);
                        app.refresh_list();
                    }
                }
                Err(error) => {
                    source_row.add_css_class("error");
                    banner.set_title(&error.to_string());
                    banner.set_revealed(true);
                }
            }
        });
    }

    dialog.set_default_widget(Some(&add));
    dialog.present(Some(&app.window));
}
