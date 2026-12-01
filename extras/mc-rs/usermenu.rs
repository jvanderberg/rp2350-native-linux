//! usermenu.rs - the F2 user menu (not ported yet).

use crate::panel::Panel;
use crate::screen::Ui;

pub fn usermenu_run(ui: &mut Ui, _p: &mut Panel, _other: &mut Panel) -> bool {
    ui.dlg_message(b"User menu", false, b"The user menu is not in this port yet.");
    false
}
