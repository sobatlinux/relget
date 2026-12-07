use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;
use gtk::gio;

pub fn build_menu() -> gio::Menu {
    let menu = gio::Menu::new();

    let actions = gio::Menu::new();
    actions.append(Some("Check All"), Some("win.check-all"));
    actions.append(Some("Keyboard Shortcuts"), Some("win.shortcuts"));

    let app = gio::Menu::new();
    app.append(Some("About Relget"), Some("win.about"));
    app.append(Some("Quit"), Some("app.quit"));

    menu.append_section(None, &actions);
    menu.append_section(None, &app);
    menu
}

pub fn show_about(parent: &impl IsA<gtk::Widget>) {
    let dialog = adw::AboutDialog::builder()
        .application_name("Relget")
        .application_icon("io.github.sobatlinux.Relget")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("SobatLinux")
        .comments("Relget tracks upstream GitHub releases and installs Fedora RPMs.")
        .website("https://github.com/sobatlinux/relget")
        .issue_url("https://github.com/sobatlinux/relget/issues")
        .copyright("© 2026 SobatLinux")
        .license_type(gtk::License::MitX11)
        .build();
    dialog.present(Some(parent));
}

pub fn show_shortcuts(parent: &impl IsA<gtk::Widget>) {
    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::new();
    group.set_title("General");

    for (title, accelerator) in [
        ("Add Application", "<Control>n"),
        ("Search", "<Control>f"),
        ("Check All", "<Control>r"),
        ("Check Selected", "<Control><Shift>r"),
        ("Copy Source", "<Control><Shift>c"),
        ("Remove Selected", "<Control><Shift>Delete"),
        ("Keyboard Shortcuts", "<Control>question"),
        ("Quit", "<Control>q"),
    ] {
        let row = adw::ActionRow::builder().title(title).build();
        let keys = gtk::ShortcutLabel::new(accelerator);
        keys.set_valign(gtk::Align::Center);
        row.add_suffix(&keys);
        group.add(&row);
    }

    page.add(&group);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new("Keyboard Shortcuts", "")));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&page));

    let dialog = adw::Dialog::builder()
        .title("Keyboard Shortcuts")
        .content_width(420)
        .content_height(480)
        .child(&toolbar)
        .build();
    dialog.present(Some(parent));
}
