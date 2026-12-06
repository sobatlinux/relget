pub mod activity_dialog;
pub mod add_dialog;
pub mod events;
pub mod format;
pub mod menu;
pub mod window;

use gtk4 as gtk;

use gtk::prelude::*;

/// Set the AT-SPI label of a widget without changing its visible text.
pub fn set_accessible_name<W>(widget: &W, name: &str)
where
    W: IsA<gtk::Widget> + IsA<gtk::Accessible>,
{
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
}

/// Set the AT-SPI description of a widget without changing its visible text.
pub fn set_accessible_description<W>(widget: &W, description: &str)
where
    W: IsA<gtk::Widget> + IsA<gtk::Accessible>,
{
    widget.update_property(&[gtk::accessible::Property::Description(description)]);
}
