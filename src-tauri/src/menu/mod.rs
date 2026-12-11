//! The menu bar (ADR 0032): macOS's standard items around the bus commands, written as Burrow's `MenuSpec`s
//! and put up through its `MenuBar`. A menu item's id is its command id, so choosing it runs the command. Each
//! item carries its command's default key; the owner's own keys (`commands::keys`) win.

use burrow_core::keybindings::KeyDefaults;
use burrow_tauri::menu::{Entry, Item, MenuBar, MenuSpec, Native, PlanOptions, plan_with};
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

/// The menu bar in the Mac order: Hamster, File, Edit, View, Go, Tax Year, Window, Help. View holds the window's
/// appearance only; what the page shows lives in Edit, Go and Tax Year.
pub fn menus() -> Vec<MenuSpec> {
    let name = crate::APP_NAME;
    vec![
        MenuSpec::grouped(
            name,
            [
                vec![Native::About.with_text(tr!("About {name}", "Über {name}"))],
                vec![keyed("app:settings", "Mod+,")],
                vec![Native::Services.with_text(tr!("Services", "Dienste"))],
                vec![
                    Native::Hide.with_text(tr!("Hide {name}", "{name} ausblenden")),
                    Native::HideOthers.with_text(tr!("Hide Others", "Andere ausblenden")),
                    Native::ShowAll.with_text(tr!("Show All", "Alle einblenden")),
                ],
                vec![Native::Quit.with_text(tr!("Quit {name}", "{name} beenden"))],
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
                vec![Native::CloseWindow.with_text(tr!("Close Window", "Fenster schließen"))],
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
                    Native::Cut.with_text(tr!("Cut", "Ausschneiden")),
                    Native::Copy.with_text(tr!("Copy", "Kopieren")),
                    Native::Paste.with_text(tr!("Paste", "Einsetzen")),
                    Native::SelectAll.with_text(tr!("Select All", "Alles auswählen")),
                ],
                vec![keyed("filter:focus", "Mod+F")],
                vec![keyed("edit:copy-link", "Mod+Alt+C")],
            ],
        ),
        MenuSpec::grouped(
            tr!("View", "Darstellung"),
            [vec![Native::Fullscreen.with_text(tr!(
                "Enter Full Screen",
                "Vollbildmodus aktivieren"
            ))]],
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
                vec![
                    Native::Minimize.with_text(tr!("Minimize", "Im Dock ablegen")),
                    Native::Maximize.with_text(tr!("Zoom", "Zoomen")),
                ],
                vec![
                    Native::BringAllToFront
                        .with_text(tr!("Bring All to Front", "Alle nach vorne bringen")),
                ],
            ],
        ),
        MenuSpec::grouped(
            tr!("Help", "Hilfe"),
            [vec![item("app:logs"), item("app:data")]],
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
    app.manage(MenuBar::new());
    refresh(app);
}

/// Shows the menus again, in the current language and with the owner's current keys.
pub fn refresh(app: &AppHandle) {
    let bar = app.state::<MenuBar>();
    let turn = bar.begin();
    let overrides = commands::keys::keybindings().overrides();
    let options = PlanOptions {
        keys_paused: bar.keys_paused(),
    };
    let plan = plan_with(
        &menus(),
        &commands::bus().available(app),
        &overrides,
        options,
    );
    bar.show(app, turn, plan);
}

/// Rests or wakes the menu's keys while Settings records a shortcut.
pub fn pause_keys(app: &AppHandle, paused: bool) {
    if app.state::<MenuBar>().pause_keys(paused) {
        refresh(app);
    }
}

/// Runs the command a menu item names; macOS's own items never reach here.
pub fn on_event(app: &AppHandle, event: MenuEvent) {
    commands::spawn(app, event.id().as_ref());
}

#[cfg(test)]
mod tests;
