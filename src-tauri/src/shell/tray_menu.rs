//! Turns the [`TrayModel`] into the real tray icon and menu.

use std::sync::{Mutex, PoisonError};

use tauri::image::Image;
use tauri::menu::{
    CheckMenuItemBuilder, IsMenuItem, Menu, MenuItemBuilder, MenuItemKind, PredefinedMenuItem,
    Submenu, SubmenuBuilder,
};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Runtime};

use crate::reaction::Reaction;
use crate::tray::{self, MenuEntry, TrayModel, TrayStatus};

const TRAY_ID: &str = "soundstarter";

/// The menu on screen and the model it shows. Only touched on the main thread.
struct Shown<R: Runtime> {
    menu: Menu<R>,
    model: TrayModel,
}

struct ShownMenu<R: Runtime>(Mutex<Shown<R>>);

/// Creates the tray icon. Clicks open the menu on every system.
pub fn create<R: Runtime>(
    app: &AppHandle<R>,
    model: &TrayModel,
    react: impl Fn(&AppHandle<R>, Reaction) + Send + Sync + 'static,
) -> tauri::Result<TrayIcon<R>> {
    let menu = menu(app, model)?;
    let icon = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(Image::from_bytes(model.icon())?)
        .tooltip(model.tooltip())
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| {
            react(app, tray::reaction(event.id().as_ref()));
            // Windows and Linux flip a check mark when it is clicked, even where nothing
            // changes (the active profile); show the real state again.
            let current = app.state::<TrayStatus>().current();
            if let Err(error) = update(app, &current) {
                log::warn!("Menü im Infobereich nicht aktualisiert: {error}");
            }
        })
        .build(app)?;
    app.manage(ShownMenu(Mutex::new(Shown { menu, model: model.clone() })));
    Ok(icon)
}

/// Brings the tray in line with the model. Must run on the main thread.
pub fn update<R: Runtime>(app: &AppHandle<R>, model: &TrayModel) -> tauri::Result<()> {
    let (Some(icon), Some(shown)) = (app.tray_by_id(TRAY_ID), app.try_state::<ShownMenu<R>>())
    else {
        return Ok(());
    };
    let mut shown = shown.0.lock().unwrap_or_else(PoisonError::into_inner);
    if shown.model.needs_new_menu(model) {
        let menu = menu(app, model)?;
        icon.set_menu(Some(menu.clone()))?;
        shown.menu = menu;
    } else {
        refresh(&shown.menu.items()?, &model.menu())?;
    }
    if shown.model.tooltip() != model.tooltip() {
        icon.set_tooltip(Some(model.tooltip()))?;
    }
    if shown.model.icon() != model.icon() {
        icon.set_icon_templated(Some(Image::from_bytes(model.icon())?))?;
    }
    shown.model = model.clone();
    Ok(())
}

/// Sets checkmarks and enabled states of a menu built from entries of the same shape.
fn refresh<R: Runtime>(items: &[MenuItemKind<R>], entries: &[MenuEntry]) -> tauri::Result<()> {
    for (item, entry) in items.iter().zip(entries) {
        match (entry, item) {
            (MenuEntry::Check { checked, .. }, MenuItemKind::Check(check)) => {
                check.set_checked(*checked)?;
            }
            (MenuEntry::Item { enabled, .. }, MenuItemKind::MenuItem(item)) => {
                item.set_enabled(*enabled)?;
            }
            (MenuEntry::Submenu { entries, .. }, MenuItemKind::Submenu(submenu)) => {
                refresh(&submenu.items()?, entries)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn menu<R: Runtime>(app: &AppHandle<R>, model: &TrayModel) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    for entry in model.menu() {
        menu.append(&*item(app, entry)?)?;
    }
    Ok(menu)
}

fn item<R: Runtime>(app: &AppHandle<R>, entry: MenuEntry) -> tauri::Result<Box<dyn IsMenuItem<R>>> {
    Ok(match entry {
        MenuEntry::Item { id, label, enabled } => {
            Box::new(MenuItemBuilder::with_id(id, label).enabled(enabled).build(app)?)
        }
        MenuEntry::Check { id, label, checked } => {
            Box::new(CheckMenuItemBuilder::with_id(id, label).checked(checked).build(app)?)
        }
        MenuEntry::Submenu { label, entries } => Box::new(submenu(app, label, entries)?),
        MenuEntry::Separator => Box::new(PredefinedMenuItem::separator(app)?),
    })
}

fn submenu<R: Runtime>(
    app: &AppHandle<R>,
    label: String,
    entries: Vec<MenuEntry>,
) -> tauri::Result<Submenu<R>> {
    let submenu = SubmenuBuilder::new(app, label).build()?;
    for entry in entries {
        submenu.append(&*item(app, entry)?)?;
    }
    Ok(submenu)
}
