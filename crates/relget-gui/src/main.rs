mod ui;

use gtk4 as gtk;
use libadwaita as adw;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;

fn main() -> glib::ExitCode {
    glib::set_application_name("relget");
    glib::set_prgname(Some("relget"));

    let app = adw::Application::builder()
        .application_id("io.github.sobatlinux.Relget")
        .build();

    let quit = gio::SimpleAction::new("quit", None);
    {
        let app = app.clone();
        quit.connect_activate(move |_, _| app.quit());
    }
    app.add_action(&quit);

    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("win.add", &["<Control>n"]);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    app.set_accels_for_action("win.check-all", &["<Control>r"]);
    app.set_accels_for_action("win.check-selected", &["<Control><Shift>r"]);
    app.set_accels_for_action("win.copy-source", &["<Control><Shift>c"]);
    app.set_accels_for_action("win.remove-selected", &["<Control><Shift>Delete"]);
    app.set_accels_for_action("win.shortcuts", &["<Control>question"]);

    app.connect_activate(ui::window::build_ui);
    app.run()
}
