use std::rc::Rc;

use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;

use relget_core::dnf::Escalation;
use relget_core::domain::{SelectionPolicy, TrackedApp};
use relget_core::error::{RelgetError, Result};
use relget_core::operations::Operations;
use relget_core::paths::Paths;
use relget_core::source::github::parse_app_ref;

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

    let tag = adw::EntryRow::new();
    tag.set_title("Release Tag");
    tag.set_tooltip_text(Some(
        "Exact tag, or a prefix ending in * (for example auth-v4*)",
    ));
    set_accessible_name(&tag, "Release tag");

    let asset = adw::EntryRow::new();
    asset.set_title("Asset Override");
    set_accessible_name(&asset, "Asset override");

    let prerelease = adw::SwitchRow::new();
    prerelease.set_title("Allow Prereleases");
    set_accessible_name(&prerelease, "Allow prereleases");

    group.add(&source);
    group.add(&tag);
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
    let track_only = gtk::Button::with_label("Track Only");
    track_only.set_tooltip_text(Some("Add to the list without installing"));
    set_accessible_name(&track_only, "Track Only");
    let install = gtk::Button::with_label("Install");
    install.add_css_class("suggested-action");
    install.set_tooltip_text(Some("Add if needed and install the latest release"));
    set_accessible_name(&install, "Install");

    let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bottom.set_halign(gtk::Align::End);
    bottom.set_margin_top(12);
    bottom.set_margin_bottom(12);
    bottom.set_margin_start(12);
    bottom.set_margin_end(12);
    bottom.append(&cancel);
    bottom.append(&track_only);
    bottom.append(&install);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new("Install Application", "")));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.add_bottom_bar(&bottom);
    toolbar.set_content(Some(&content));

    let dialog = adw::Dialog::builder()
        .title("Install Application")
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
        let install = install.downgrade();
        source.connect_entry_activated(move |_| {
            if let Some(install) = install.upgrade() {
                install.emit_clicked();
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
        let source = source.clone();
        let tag_row = tag.clone();
        let asset = asset.clone();
        let prerelease = prerelease.clone();
        install.connect_clicked(move |_| {
            let source_text = source.text().to_string();
            let tag_text = tag_row.text().trim().to_owned();
            let asset_text = asset.text().trim().to_owned();
            let policy = SelectionPolicy {
                prereleases: prerelease.is_active(),
                tag: (!tag_text.is_empty()).then_some(tag_text),
                asset_override: (!asset_text.is_empty()).then_some(asset_text),
                ..SelectionPolicy::default()
            };

            match find_or_add(&paths, &source_text, policy) {
                Ok((tracked, created)) => {
                    if let Some(dialog) = dialog.upgrade() {
                        dialog.close();
                    }
                    if let Some(app) = app.upgrade() {
                        let note = if created {
                            None
                        } else {
                            Some(format!("Using existing tracking for {}", tracked.id))
                        };
                        app.install_from_add(tracked.id, created, note);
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

    {
        let paths = app.paths.clone();
        let dialog = dialog.downgrade();
        let app = Rc::downgrade(app);
        let banner = banner.clone();
        let source_row = source.clone();
        let source = source.clone();
        let tag_row = tag.clone();
        let asset = asset.clone();
        let prerelease = prerelease.clone();
        track_only.connect_clicked(move |_| {
            let source_text = source.text().to_string();
            let tag_text = tag_row.text().trim().to_owned();
            let asset_text = asset.text().trim().to_owned();
            let policy = SelectionPolicy {
                prereleases: prerelease.is_active(),
                tag: (!tag_text.is_empty()).then_some(tag_text),
                asset_override: (!asset_text.is_empty()).then_some(asset_text),
                ..SelectionPolicy::default()
            };

            match find_or_add(&paths, &source_text, policy) {
                Ok((tracked, created)) => {
                    if created {
                        if let Some(dialog) = dialog.upgrade() {
                            dialog.close();
                        }
                        if let Some(app) = app.upgrade() {
                            app.track_from_add(
                                tracked.id.clone(),
                                Some(format!("Tracking {}", tracked.id)),
                            );
                        }
                    } else {
                        source_row.add_css_class("error");
                        banner.set_title(&format!("{} is already tracked", tracked.id));
                        banner.set_revealed(true);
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

    dialog.set_default_widget(Some(&install));
    dialog.present(Some(&app.window));
}

fn find_or_add(paths: &Paths, input: &str, policy: SelectionPolicy) -> Result<(TrackedApp, bool)> {
    let inline_tag = parse_app_ref(input).ok().and_then(|(_, tag)| tag);
    if let (Some(inline), Some(field)) = (inline_tag.as_deref(), policy.tag.as_deref()) {
        if inline != field {
            return Err(RelgetError::Usage(format!(
                "conflicting release tags `{inline}` and `{field}`"
            )));
        }
    }

    let lookup = if input.contains('#') {
        input.to_owned()
    } else if let Some(tag) = policy.tag.as_deref() {
        format!("{input}#{tag}")
    } else {
        input.to_owned()
    };

    let mut operations = Operations::open(paths.clone(), Escalation::Pkexec)?;
    match operations.find_app(&lookup) {
        Ok(app) => Ok((app, false)),
        Err(_) => {
            let app = operations.add_source(input, policy)?;
            Ok((app, true))
        }
    }
}
