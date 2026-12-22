//! The menu bar (ADR 0032): macOS's standard items around the bus commands, written as Burrow's `MenuSpec`s
//! and put up through its `MenuBar`. A menu item's id is its command id, so choosing it runs the command. Each
//! item carries its command's default key; the owner's own keys (`commands::keys`) win.

use burrow_core::keybindings::KeyDefaults;
use burrow_tauri::menu::{Entry, Item, MenuBar, MenuSpec, Native};
use tauri::menu::MenuEvent;
use tauri::{AppHandle, Manager};

use crate::commands;
use crate::tr;

fn label(id: &'static str) -> &'static str {
    commands::title(id).map_or(id, |title| title.get())
}

fn item(id: &'static str) -> Entry {
    Item::new(label(id), id).into()
}

fn keyed(id: &'static str, key: &str) -> Entry {
    Item::new(label(id), id).key(key).into()
}

/// The text of an item macOS implements itself, in the app's language.
pub fn native_label(native: Native) -> String {
    let name = crate::APP_NAME;
    match native {
        Native::About => tr!("About {name}", "Über {name}"),
        Native::Services => tr!("Services", "Dienste"),
        Native::Hide => tr!("Hide {name}", "{name} ausblenden"),
        Native::HideOthers => tr!("Hide Others", "Andere ausblenden"),
        Native::ShowAll => tr!("Show All", "Alle einblenden"),
        Native::Quit => tr!("Quit {name}", "{name} beenden"),
        Native::Undo => tr!("Undo", "Widerrufen"),
        Native::Redo => tr!("Redo", "Wiederholen"),
        Native::Cut => tr!("Cut", "Ausschneiden"),
        Native::Copy => tr!("Copy", "Kopieren"),
        Native::Paste => tr!("Paste", "Einsetzen"),
        Native::SelectAll => tr!("Select All", "Alles auswählen"),
        Native::Minimize => tr!("Minimize", "Im Dock ablegen"),
        Native::Maximize => tr!("Zoom", "Zoomen"),
        Native::Fullscreen => tr!("Enter Full Screen", "Vollbildmodus aktivieren"),
        Native::BringAllToFront => tr!("Bring All to Front", "Alle nach vorne bringen"),
        Native::CloseWindow => tr!("Close Window", "Fenster schließen"),
    }
}

fn native(native: Native) -> Entry {
    native.with_text(native_label(native))
}

/// The menu bar in the Mac order: Hamster, File, Edit, View, Go, Tax Year, Window, Help. View holds the window's
/// appearance only; what the page shows lives in Edit, Go and Tax Year.
pub fn menus() -> Vec<MenuSpec> {
    let name = crate::APP_NAME;
    vec![
        MenuSpec::grouped(
            name,
            [
                vec![native(Native::About)],
                vec![keyed("app:settings", "Mod+,")],
                vec![native(Native::Services)],
                vec![
                    native(Native::Hide),
                    native(Native::HideOthers),
                    native(Native::ShowAll),
                ],
                vec![native(Native::Quit)],
            ],
        ),
        MenuSpec::grouped(
            tr!("File", "Ablage"),
            [
                vec![
                    keyed("statement:import", "Mod+I"),
                    keyed("document:add", "Mod+O"),
                    item("payslip:add"),
                    item("other:add"),
                    keyed("subscription:new", "Mod+N"),
                ],
                vec![native(Native::CloseWindow)],
            ],
        ),
        MenuSpec::grouped(
            tr!("Edit", "Bearbeiten"),
            [
                vec![
                    keyed("edit:undo", "Mod+Z"),
                    keyed("edit:redo", "Mod+Shift+Z"),
                ],
                vec![
                    native(Native::Cut),
                    native(Native::Copy),
                    native(Native::Paste),
                    native(Native::SelectAll),
                ],
                vec![keyed("filter:focus", "Mod+F")],
                vec![keyed("edit:copy-link", "Mod+Alt+C")],
            ],
        ),
        MenuSpec::grouped(
            tr!("View", "Darstellung"),
            [vec![native(Native::Fullscreen)]],
        ),
        MenuSpec::grouped(
            tr!("Go", "Gehe zu"),
            [
                vec![keyed("palette:open", "Mod+K")],
                vec![
                    keyed("go:today", "Mod+1"),
                    keyed("go:subscriptions", "Mod+2"),
                    keyed("go:statements", "Mod+3"),
                    keyed("go:documents", "Mod+4"),
                    item("go:review"),
                ],
                vec![
                    keyed("go:year:newest", "Mod+5"),
                    keyed("go:year:second", "Mod+6"),
                    keyed("go:year:third", "Mod+7"),
                    keyed("go:year:fourth", "Mod+8"),
                    keyed("go:year:fifth", "Mod+9"),
                ],
                vec![keyed("go:back", "Mod+["), keyed("go:forward", "Mod+]")],
            ],
        ),
        MenuSpec::grouped(
            tr!("Tax Year", "Steuerjahr"),
            [
                vec![keyed("year:export", "Mod+E")],
                vec![item("year:categories"), item("year:ruleset")],
                vec![
                    keyed("view:payslips", "Mod+Alt+L"),
                    item("year:log"),
                    item("year:archive"),
                    item("year:snapshot"),
                ],
                vec![item("year:close"), item("year:reopen")],
            ],
        ),
        MenuSpec::grouped(
            tr!("Window", "Fenster"),
            [
                vec![native(Native::Minimize), native(Native::Maximize)],
                vec![
                    Native::BringAllToFront
                        .with_text(tr!("Bring All to Front", "Alle nach vorne bringen")),
                ],
            ],
        ),
        MenuSpec::grouped(
            tr!("Help", "Hilfe"),
            [vec![
                item("app:logs"),
                item("app:usage-log"),
                item("app:data"),
            ]],
        ),
    ]
}

/// Each menu command's default key, from the menu items.
pub fn default_keys() -> KeyDefaults {
    KeyDefaults::new(
        menus()
            .into_iter()
            .flat_map(|menu| menu.entries)
            .filter_map(|entry| match entry {
                Entry::Item(item) => Some((item.command, item.key)),
                _ => None,
            }),
    )
}

/// Puts the menu bar up; called once from `setup`, on the main thread.
pub fn show_first(app: &AppHandle) {
    app.manage(MenuBar::new().with_keys(|| commands::keys::keybindings().overrides()));
    refresh(app);
}

/// Shows the menus again, in the current language and with the owner's current keys.
pub fn refresh(app: &AppHandle) {
    let bar = app.state::<MenuBar>();
    let turn = bar.begin();
    let plan = bar.plan(&menus(), &commands::bus().available(app));
    bar.show(app, turn, plan);
}

/// Rests or wakes the menu's keys while Settings records a shortcut.
pub fn pause_keys(app: &AppHandle, paused: bool) {
    if app.state::<MenuBar>().pause_keys(paused) {
        refresh(app);
    }
}

/// Wakes keys a recording left resting once its window loses the focus or goes away. Window events can
/// arrive before `show_first` manages the bar.
pub fn wake_keys_on(app: &AppHandle, event: &tauri::WindowEvent) {
    if app
        .try_state::<MenuBar>()
        .is_some_and(|bar| bar.wake_keys_on(event))
    {
        refresh(app);
    }
}

/// Runs the command a menu item names; macOS's own items never reach here.
pub fn on_event(app: &AppHandle, event: MenuEvent) {
    crate::usage::record_command(app, event.id().as_ref(), crate::usage::Via::Menu);
    commands::spawn(app, event.id().as_ref());
}

#[cfg(test)]
mod tests;
