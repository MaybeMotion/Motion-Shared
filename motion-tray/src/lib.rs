//! One MotionHub tray menu, with each application's original menu underneath it.
//! Everything runs on the tray's existing Windows message loop. No files, sockets,
//! background polling threads, or changes to application command handlers.

#![cfg(windows)]

mod windows;
use std::{cell::Cell, rc::Rc};
use tray_icon::{menu::ContextMenu, Icon};
pub use windows::Host;

/// A tray icon that joins MotionHub when available and restores itself on loss
/// of the host. The inner icon (and its command window) stays alive throughout.
#[derive(Clone)]
pub struct TrayIcon {
    inner: tray_icon::TrayIcon,
    client: Rc<windows::Client>,
}

impl std::ops::Deref for TrayIcon {
    type Target = tray_icon::TrayIcon;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl TrayIcon {
    pub fn set_menu(&self, menu: Option<Box<dyn ContextMenu>>) {
        self.client.invalidate();
        self.client
            .menu
            .set(menu.as_ref().map_or(0, |m| m.hpopupmenu()));
        self.inner.set_menu(menu);
    }
}

/// The subset of tray-icon's builder used by the suite. The explicit name is
/// stable even when the tooltip changes to describe playback or progress.
pub struct TrayIconBuilder {
    inner: tray_icon::TrayIconBuilder,
    name: String,
    menu: isize,
}

impl TrayIconBuilder {
    pub fn new(name: &str) -> Self {
        Self {
            inner: tray_icon::TrayIconBuilder::new(),
            name: name.into(),
            menu: 0,
        }
    }
    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.inner = self.inner.with_icon(icon);
        self
    }
    pub fn with_tooltip(mut self, text: impl AsRef<str>) -> Self {
        self.inner = self.inner.with_tooltip(text);
        self
    }
    pub fn with_menu(mut self, menu: Box<dyn ContextMenu>) -> Self {
        self.menu = menu.hpopupmenu();
        self.inner = self.inner.with_menu(menu);
        self
    }
    pub fn with_menu_on_left_click(mut self, enabled: bool) -> Self {
        self.inner = self.inner.with_menu_on_left_click(enabled);
        self
    }
    pub fn build(self) -> tray_icon::Result<TrayIcon> {
        let inner = self.inner.build()?;
        let client = windows::Client::start(self.name, inner.clone(), Cell::new(self.menu));
        Ok(TrayIcon { inner, client })
    }
}
