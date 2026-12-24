#![windows_subsystem = "windows"]
use resolution_switch::{
    Action, Catalog, Click, DEVICES, Failure, MODES, Mode, Shortcut, Swap, switch,
};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Devices::Display::*, Foundation::*, Graphics::Dwm::*, Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW, UI::Input::KeyboardAndMouse::*,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

#[derive(Clone, Copy, PartialEq)]
struct Device {
    index: u32,
    name: [u16; 32],
    id: [u16; 128],
}
impl Device {
    fn at(index: u32) -> Option<(Self, u32)> {
        let mut d = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(null(), index, &mut d, 0) } == 0 {
            return None;
        }
        Some((
            Self {
                index,
                name: d.DeviceName,
                id: d.DeviceID,
            },
            d.StateFlags,
        ))
    }
    fn active(self) -> bool {
        Self::at(self.index)
            .is_some_and(|(d, s)| d == self && s & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0)
    }
    fn read(self, index: u32) -> Option<Mode> {
        let mut m = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if unsafe { EnumDisplaySettingsW(self.name.as_ptr(), index, &mut m) } == 0 {
            return None;
        }
        Some(Mode(m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency))
    }
    fn modes(self) -> impl Iterator<Item = Mode> {
        (0..MODES).map_while(move |i| self.read(i))
    }
    fn current(self) -> Option<Mode> {
        self.read(ENUM_CURRENT_SETTINGS)
    }
    fn checked_current(self) -> Option<Mode> {
        if self.active() { self.current() } else { None }
    }
    fn change(self, m: Mode, test: bool) -> bool {
        if !self.active() {
            return false;
        }
        let mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            dmFields: DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY,
            dmPelsWidth: m.0,
            dmPelsHeight: m.1,
            dmDisplayFrequency: m.2,
            ..Default::default()
        };
        // Device name is checked for termination in snapshot. Never write the registry.
        let flags = if test { CDS_TEST } else { 0 };
        unsafe {
            ChangeDisplaySettingsExW(self.name.as_ptr(), &mode, null_mut(), flags, null())
                == DISP_CHANGE_SUCCESSFUL
        }
    }
}
fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
}

// Optional labels only. A failed name query must not disable switching.
fn display_names() -> Vec<(String, String)> {
    let (mut count, mut modes_count) = (0, 0);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut count, &mut modes_count) != 0
            || count == 0
            || count > DEVICES
            || modes_count == 0
            || modes_count > DEVICES * 4
        {
            return vec![];
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut count,
            paths.as_mut_ptr(),
            &mut modes_count,
            modes.as_mut_ptr(),
            null_mut(),
        ) != 0
        {
            return vec![];
        }
        let mut result = vec![];
        for path in paths.iter().take(count as usize) {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..Default::default()
            };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&raw mut source.header) == 0
                && DisplayConfigGetDeviceInfo(&raw mut target.header) == 0
            {
                result.push((
                    wide(&source.viewGdiDeviceName),
                    wide(&target.monitorFriendlyDeviceName),
                ));
            }
        }
        result
    }
}
struct Screen {
    device: Option<Device>,
    primary: bool,
    title: String,
    before: Option<Mode>,
    catalog: Catalog,
}
fn devices() -> impl Iterator<Item = (Device, u32)> {
    (0..DEVICES).map_while(Device::at).filter(|(d, flags)| {
        flags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 && d.name[0] != 0 && d.name.contains(&0)
    })
}
fn snapshot() -> Vec<Screen> {
    let names = display_names();
    let mut out = vec![];
    for (d, flags) in devices() {
        let id = wide(&d.name);
        let names: Vec<_> = names
            .iter()
            .filter(|(key, _)| *key == id)
            .map(|(_, s)| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let title = if names.is_empty() {
            format!("Экран {}", d.index + 1)
        } else {
            names.join(" + ")
        };
        out.push(Screen {
            device: Some(d),
            primary: flags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0,
            title,
            before: d.current(),
            catalog: Catalog::new(d.modes()),
        });
    }
    if out.is_empty() {
        out.push(Screen {
            device: None,
            primary: false,
            title: "Нет экранов".into(),
            before: None,
            catalog: Catalog::new(std::iter::empty()),
        });
    }
    out
}
const W: i32 = 864;
const H: i32 = 556;
const MOUSE_LEAVE: u32 = 0x02a3;
const HOTKEY: usize = 31;

#[derive(Clone, Copy)]
struct Area(i32, i32, i32, i32);
impl Area {
    fn contains(self, x: i32, y: i32) -> bool {
        (self.0..self.0 + self.2).contains(&x) && (self.1..self.1 + self.3).contains(&y)
    }
    fn rect(self) -> RECT {
        RECT {
            left: self.0,
            top: self.1,
            right: self.0 + self.2,
            bottom: self.1 + self.3,
        }
    }
}
const VISIBLE: usize = 5;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Panel {
    Rates(usize),
    Custom,
    Settings,
}
fn register(hwnd: HWND, id: usize, shortcut: Shortcut) -> bool {
    shortcut.valid()
        && unsafe { RegisterHotKey(hwnd, id as i32, shortcut.0 | MOD_NOREPEAT, shortcut.1) != 0 }
}
fn modifiers() -> u32 {
    let down = |key: u16| unsafe { GetKeyState(key as i32) < 0 };
    u32::from(down(VK_MENU))
        | (u32::from(down(VK_CONTROL)) << 1)
        | (u32::from(down(VK_SHIFT)) << 2)
        | (u32::from(down(VK_LWIN) || down(VK_RWIN)) << 3)
}
struct App {
    screens: Vec<Screen>,
    index: usize,
    history: Option<(Device, Swap)>,
    global: bool,
    shortcut: Shortcut,
    hot_id: usize,
    pending: Option<Shortcut>,
    panel: Option<Panel>,
    offset: usize,
    fields: [String; 3],
    field: usize,
    overlay: Vec<(Area, Action)>,
    hover: Option<Action>,
    click: Click,
    focus: Option<Mode>,
    status: String,
    tracking: bool,
    wheel: i32,
    controls: Vec<(Area, Action)>,
}
impl App {
    fn new(screens: Vec<Screen>) -> Self {
        let mut state = Self {
            screens,
            index: 0,
            history: None,
            global: false,
            shortcut: Shortcut::DEFAULT,
            hot_id: HOTKEY,
            pending: None,
            panel: None,
            offset: 0,
            fields: Default::default(),
            field: 0,
            overlay: Vec::new(),
            hover: None,
            click: Click::default(),
            focus: None,
            status: String::new(),
            tracking: false,
            controls: Vec::new(),
            wheel: 0,
        };
        state.layout();
        state
    }

    fn screen(&self) -> &Screen {
        &self.screens[self.index]
    }
    fn popup(&self) -> Area {
        match self.panel {
            Some(Panel::Rates(i)) => Area(453, (237 + i as i32 * 36 - 87).clamp(92, 258), 222, 264),
            Some(Panel::Settings) => Area(368, 58, 472, 209),
            _ => Area(214, 208, 490, 204),
        }
    }
    fn layout(&mut self) {
        let mut items = std::mem::take(&mut self.controls);
        items.clear();
        items.extend([
            (Area(696, 14, 44, 37), Action::Undo),
            (Area(746, 14, 44, 37), Action::Refresh),
            (Area(796, 14, 44, 37), Action::Settings),
            (Area(24, 164, 78, 36), Action::All),
            (Area(109, 164, 147, 36), Action::Starred),
            (Area(269, 164, 210, 36), Action::Custom),
        ]);
        let count = self.screens.len().min(5);
        let width = (665 / count as i32).min(222);
        let first = self.index.saturating_sub(2).min(self.screens.len() - count);
        for j in 0..count {
            items.push((
                Area(24 + j as i32 * width, 14, width - 7, 37),
                Action::Monitor(first + j),
            ));
        }
        let c = &self.screen().catalog;
        if c.page > 0 {
            items.push((Area(762, 164, 36, 36), Action::Prev));
        }
        if c.page + 1 < c.page_count() {
            items.push((Area(804, 164, 36, 36), Action::Next));
        }
        for (i, row) in c.page_rows().enumerate() {
            let y = 237 + i as i32 * 36;
            items.push((Area(29, y, 32, 30), Action::Favorite(row.size)));
            if let Some(m) = self
                .focus
                .filter(|m| row.modes.contains(m))
                .or(row.preferred)
                .or_else(|| {
                    self.screen()
                        .before
                        .and_then(|old| row.modes.iter().copied().find(|m| m.2 == old.2))
                })
                .or_else(|| row.modes.last().copied())
            {
                items.push((Area(65, y, 618, 30), Action::Apply(m)));
                items.push((Area(687, y, 145, 30), Action::Rates(i, m)));
            }
        }
        self.controls = items;
        let mut overlay = std::mem::take(&mut self.overlay);
        overlay.clear();
        if let Some(panel) = self.panel {
            let Area(x, y, w, _) = self.popup();
            overlay.push((Area(x + w - 39, y + 6, 32, 30), Action::Close));
            match panel {
                Panel::Rates(i) => {
                    if let Some(row) = self.screen().catalog.page_rows().nth(i) {
                        for (j, m) in row
                            .modes
                            .iter()
                            .rev()
                            .skip(self.offset)
                            .take(VISIBLE)
                            .enumerate()
                        {
                            overlay.push((
                                Area(x + 10, y + 42 + 32 * j as i32, 164, 30),
                                Action::Pick(*m),
                            ));
                        }
                        if self.offset > 0 {
                            overlay.push((Area(x + 179, y + 42, 33, 36), Action::Scroll(false)));
                        }
                        if self.offset + VISIBLE < row.modes.len() {
                            overlay.push((Area(x + 179, y + 164, 33, 36), Action::Scroll(true)));
                        }
                    }
                    overlay.push((Area(x + 10, y + 214, 149, 38), Action::Field(0)));
                    overlay.push((Area(x + 164, y + 214, 48, 38), Action::Save));
                }
                Panel::Custom => {
                    for j in 0..3 {
                        overlay.push((
                            Area(x + 17 + j * 154, y + 78, 145, 43),
                            Action::Field(j as usize),
                        ));
                    }
                    overlay.push((Area(x + 17, y + 140, w - 34, 44), Action::Save));
                }
                Panel::Settings => overlay.push((Area(x + 17, y + 151, w - 34, 41), Action::Save)),
            }
        }
        self.overlay = overlay;
    }
    fn targets(&self) -> &[(Area, Action)] {
        if self.panel.is_some() {
            &self.overlay
        } else {
            &self.controls
        }
    }
    fn hit(&self, param: LPARAM) -> Option<Action> {
        let (x, y) = (param as i16 as i32, (param >> 16) as i16 as i32);
        self.targets()
            .iter()
            .rev()
            .find(|(a, _)| a.contains(x, y))
            .map(|(_, a)| *a)
            .or_else(|| {
                (self.panel.is_some() && !self.popup().contains(x, y)).then_some(Action::Close)
            })
    }
    fn clear(&mut self) {
        self.panel = None;
        self.pending = None;
        self.field = 0;
        self.fields = Default::default();
        self.offset = 0;
        self.hover = None;
        self.click.0 = None;
        self.focus = None;
        self.status.clear();
    }
    fn refresh(&mut self) {
        let dev = self.screen().device;
        let mut screens = snapshot();
        for screen in &mut screens {
            if let Some(old) = self
                .screens
                .iter()
                .find(|s| s.device == screen.device && s.title == screen.title)
            {
                if let (Some(d), Some(current)) = (screen.device, screen.before) {
                    screen.catalog.restore_manual(&old.catalog, |m| {
                        d.checked_current() == Some(current)
                            && d.change(current, true)
                            && d.change(m, true)
                    });
                }
                screen.catalog.inherit(&old.catalog);
            }
        }
        self.index = screens.iter().position(|s| s.device == dev).unwrap_or(0);
        if let Some((d, pair)) = self.history
            && !screens.iter().any(|s| {
                s.device == Some(d)
                    && s.before == Some(pair.active)
                    && self
                        .screens
                        .iter()
                        .any(|old| old.device == s.device && old.title == s.title)
            })
        {
            self.history = None;
        }
        self.screens = screens;
        self.clear();
    }
    // A repeated notification for our own change must not rebuild every catalogue.
    fn display_event(&mut self, topology: bool) -> bool {
        if !topology
            && devices()
                .map(|(d, f)| (Some(d), f & DISPLAY_DEVICE_PRIMARY_DEVICE != 0, d.current()))
                .eq(self.screens.iter().map(|s| (s.device, s.primary, s.before)))
        {
            return false;
        }
        let had_history = self.history.is_some();
        self.refresh();
        if had_history && self.history.is_none() {
            self.status = "Режим изменился извне. История возврата сброшена.".into();
        }
        self.layout();
        true
    }
    fn change_mode(&mut self, d: Device, old: Mode, new: Mode) {
        if old == new {
            if d.checked_current() == Some(old) {
                self.screens[self.index].catalog.prefer(old);
            } else {
                self.refresh();
                self.status = "Текущий режим изменился. Список обновлён.".into();
            }
            return;
        }
        let Some(i) = self.screens.iter().position(|s| s.device == Some(d)) else {
            self.refresh();
            return;
        };
        let result = switch(
            old,
            new,
            self.screens[i].catalog.all_modes(),
            || d.checked_current(),
            |m, test| d.change(m, test),
        );
        if let Ok(pair) = result {
            self.history = Some((d, pair));
            self.screens[i].before = Some(pair.active);
            self.screens[i].catalog.prefer(pair.active);
            self.clear();
        } else {
            self.refresh();
        }
        self.status = match result {
            Ok(_) => String::new(),
            Err(Failure::Stale) => "Список обновлён. Режим изменился или недоступен.".into(),
            Err(Failure::Rejected) => "Windows отклонила режим. Выберите другую частоту.".into(),
            Err(Failure::Recovered) => {
                "Не удалось применить режим. Возвращены прежние параметры.".into()
            }
            Err(Failure::Unverified) => {
                "Не удалось проверить результат. Проверьте параметры экрана Windows.".into()
            }
        };
    }
    fn move_page(&mut self, forward: bool, steps: usize) {
        self.click.0 = None;
        self.hover = None;
        let advance = |n: usize, last: usize| {
            if forward {
                n.saturating_add(steps).min(last)
            } else {
                n.saturating_sub(steps)
            }
        };
        match self.panel {
            Some(Panel::Rates(i)) => {
                let len = self
                    .screen()
                    .catalog
                    .page_rows()
                    .nth(i)
                    .map_or(0, |r| r.modes.len());
                self.offset = advance(self.offset, len.saturating_sub(VISIBLE));
            }
            None => {
                let c = &mut self.screens[self.index].catalog;
                c.page = advance(c.page, c.page_count() - 1);
                self.focus = None;
            }
            _ => {}
        }
    }
    fn bind(&mut self, hwnd: HWND) {
        let Some(next) = self.pending.filter(|s| s.valid()) else {
            self.status = "Нажмите новое сочетание клавиш.".into();
            return;
        };
        if self.global && next == self.shortcut {
            self.clear();
            return;
        }
        let id = if self.hot_id == HOTKEY {
            HOTKEY + 1
        } else {
            HOTKEY
        };
        if !register(hwnd, id, next) {
            self.status = "Сочетание занято или недоступно. Выберите другое.".into();
            return;
        }
        if self.global && unsafe { UnregisterHotKey(hwnd, self.hot_id as i32) } == 0 {
            unsafe {
                UnregisterHotKey(hwnd, id as i32);
            }
            self.status = "Не удалось заменить сочетание.".into();
            return;
        }
        self.shortcut = next;
        self.hot_id = id;
        self.global = true;
        self.clear();
    }
    fn manual(&mut self) {
        let number = |i: usize| self.fields[i].parse().unwrap_or(0);
        let rate = matches!(self.panel, Some(Panel::Rates(_)));
        let m = match self.panel {
            Some(Panel::Rates(i)) => {
                let Some((w, h)) = self.screen().catalog.page_rows().nth(i).map(|r| r.size) else {
                    return;
                };
                Mode(w, h, number(0))
            }
            Some(Panel::Custom) => Mode(number(0), number(1), number(2)),
            _ => return,
        };
        if !m.valid() || !(2..=10000).contains(&m.2) {
            self.status = "Проверьте размеры и частоту в Гц.".into();
            return;
        }
        let s = &mut self.screens[self.index];
        let (Some(d), Some(old)) = (s.device, s.before) else {
            self.status = "Нет активного экрана.".into();
            return;
        };
        if !s.catalog.add_checked(m, |mode| {
            d.checked_current() == Some(old)
                && d.change(old, true)
                && d.change(mode, true)
                && d.checked_current() == Some(old)
        }) {
            self.status = "Режим не прошёл проверку Windows. Настройки не изменены.".into();
            return;
        }
        self.clear();
        if rate {
            self.change_mode(d, old, m);
        } else {
            self.status = format!("Добавлено   {} × {}    ·    {} Гц", m.0, m.1, m.2);
        }
    }
    fn act(&mut self, hwnd: HWND, a: Action) {
        self.click.0 = None;
        self.hover = None;
        if !matches!(a, Action::Prev | Action::Next | Action::Scroll(_)) {
            self.wheel = 0;
        }
        match a {
            Action::Refresh => self.refresh(),
            Action::Monitor(i) => {
                self.clear();
                self.index = i;
            }
            Action::Favorite(size) => {
                self.clear();
                self.screens[self.index].catalog.toggle(size);
            }
            Action::All | Action::Starred => {
                self.clear();
                let c = &mut self.screens[self.index].catalog;
                c.starred = a == Action::Starred;
                c.page = 0;
                c.filter();
            }
            Action::Prev | Action::Next => self.move_page(a == Action::Next, 1),
            Action::Scroll(f) => self.move_page(f, 1),
            Action::Undo => {
                self.clear();
                if let Some((d, pair)) = self.history {
                    self.change_mode(d, pair.active, pair.previous);
                } else {
                    self.status = "Нет предыдущего режима.".into();
                }
            }
            Action::Apply(m) | Action::Pick(m) => {
                self.clear();
                if let (Some(d), Some(old)) = (self.screen().device, self.screen().before) {
                    self.change_mode(d, old, m);
                }
            }
            Action::Rates(i, m) => {
                self.clear();
                self.panel = Some(Panel::Rates(i));
                if let Some(row) = self.screens[self.index].catalog.page_rows().nth(i) {
                    let pos = row
                        .modes
                        .iter()
                        .rev()
                        .position(|mode| *mode == m)
                        .unwrap_or(0);
                    self.offset = pos
                        .saturating_sub(2)
                        .min(row.modes.len().saturating_sub(VISIBLE));
                }
            }
            Action::Close => self.clear(),
            Action::Custom => {
                self.clear();
                self.panel = Some(Panel::Custom);
            }
            Action::Settings => {
                self.clear();
                self.panel = Some(Panel::Settings);
                self.pending = Some(self.shortcut);
            }
            Action::Field(i) => {
                self.field = i;
                self.status.clear();
            }
            Action::Save => {
                if self.panel == Some(Panel::Settings) {
                    self.bind(hwnd);
                } else {
                    self.manual();
                }
            }
        }
    }
    fn keyboard(&mut self, key: usize, mods: u32) -> Option<Action> {
        if key == 27 {
            return Some(Action::Close);
        }
        if self.panel == Some(Panel::Settings) {
            if key == 13 {
                return Some(Action::Save);
            }
            let s = Shortcut(mods, key as u32);
            if s.valid() {
                self.pending = Some(s);
                self.status.clear();
            } else if !matches!(key, 16..=18) {
                self.pending = None;
                self.status = "Используйте два модификатора и букву или цифру.".into();
            }
            return None;
        }
        if !self.global && self.shortcut == Shortcut(mods, key as u32) {
            return Some(Action::Undo);
        }
        if self.panel.is_some() {
            self.click.0 = None;
            match key {
                13 => return Some(Action::Save),
                38 | 40 => return Some(Action::Scroll(key == 40)),
                9 if self.panel == Some(Panel::Custom) => {
                    self.field = (self.field + if mods == 4 { 2 } else { 1 }) % 3
                }
                8 => {
                    self.fields[self.field].pop();
                }
                48..=57 | 96..=105 if mods == 0 && self.fields[self.field].len() < 5 => {
                    self.fields[self.field].push(if key < 58 {
                        key as u8 as char
                    } else {
                        (key - 48) as u8 as char
                    });
                }
                _ => return None,
            }
            self.status.clear();
            return None;
        }
        if mods != 0 {
            return None;
        }
        match key {
            37 => Some(Action::Prev),
            39 => Some(Action::Next),
            116 => Some(Action::Refresh),
            13 => self.focus.map(Action::Apply),
            38 | 40 => {
                let modes = || {
                    self.screen()
                        .catalog
                        .page_rows()
                        .flat_map(|r| r.modes.iter().copied())
                };
                let n = modes().count();
                if n > 0 {
                    let i = modes()
                        .position(|m| Some(m) == self.focus)
                        .map_or(if key == 40 { 0 } else { n - 1 }, |i| {
                            (i + if key == 40 { 1 } else { n - 1 }) % n
                        });
                    let selected = modes().nth(i);
                    self.focus = selected;
                    self.layout();
                }
                None
            }
            _ => None,
        }
    }
    fn input(&mut self, hwnd: HWND, msg: u32, key: WPARAM, param: LPARAM) -> bool {
        let action = match msg {
            WM_MOUSEMOVE => {
                if !self.tracking {
                    let mut tracking = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    self.tracking = unsafe { TrackMouseEvent(&mut tracking) } != 0;
                }
                let hit = self.hit(param);
                if hit.is_some() && hit != Some(Action::Close) {
                    unsafe {
                        SetCursor(LoadCursorW(
                            null_mut(),
                            if matches!(hit, Some(Action::Field(_))) {
                                IDC_IBEAM
                            } else {
                                IDC_HAND
                            },
                        ));
                    }
                }
                if hit != self.hover {
                    for (area, action) in self.targets() {
                        if Some(*action) == self.hover || Some(*action) == hit {
                            unsafe {
                                let dirty = if matches!(action, Action::Apply(_)) {
                                    Area(24, area.1 - 3, 816, 35)
                                } else {
                                    *area
                                };
                                InvalidateRect(hwnd, &dirty.rect(), 0);
                            }
                        }
                    }
                    if matches!(hit, Some(Action::Undo | Action::Refresh | Action::Settings))
                        || matches!(
                            self.hover,
                            Some(Action::Undo | Action::Refresh | Action::Settings)
                        )
                    {
                        unsafe {
                            InvalidateRect(hwnd, &Area(0, 522, W, 34).rect(), 0);
                        }
                    }
                    self.hover = hit;
                }
                return true;
            }
            MOUSE_LEAVE => {
                self.tracking = false;
                self.hover = None;
                self.click.0 = None;
                return true;
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // A second click can land on a mode just revealed by the first one.
                self.click.0 = self.hit(param).filter(|a| {
                    msg != WM_LBUTTONDBLCLK || matches!(a, Action::Next | Action::Prev)
                });
                return true;
            }
            WM_LBUTTONUP => {
                let hit = self.hit(param);
                self.click.release(hit)
            }
            WM_MOUSEWHEEL => {
                self.wheel += (key >> 16) as i16 as i32;
                if self.wheel.abs() < 120 {
                    return true;
                }
                let forward = self.wheel < 0;
                let steps = (self.wheel.abs() / 120) as usize;
                self.wheel %= 120;
                self.move_page(forward, steps);
                self.layout();
                None
            }
            WM_HOTKEY
                if self.global
                    && key == self.hot_id
                    && self.shortcut == Shortcut((param & 0xffff) as u32, (param >> 16) as u32) =>
            {
                if self.panel == Some(Panel::Settings) {
                    self.pending = Some(self.shortcut);
                    None
                } else {
                    Some(Action::Undo)
                }
            }
            WM_SYSKEYDOWN | WM_KEYDOWN if param & (1 << 30) == 0 => {
                let mods = modifiers();
                if msg == WM_SYSKEYDOWN
                    && (key == 0x73
                        || (self.panel != Some(Panel::Settings)
                            && self.shortcut != Shortcut(mods, key as u32)))
                {
                    return false;
                }
                self.keyboard(key, mods)
            }
            _ => return false,
        };
        if let Some(a) = action {
            self.act(hwnd, a);
            self.layout();
        }
        true
    }
}
thread_local! {static PENDING:Cell<u8>=const{Cell::new(0)}; static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
const BG: u32 = 0x0e171b;
const WHITE: u32 = 0xf1f5fa;
const SOFT: u32 = 0xabc2c1;
const MINT: u32 = 0x72ebbc;
const TILE: u32 = 0x203236;
fn rgb(c: u32) -> u32 {
    (c >> 16) | ((c & 255) << 16) | (c & 0xff00)
}
// Retain a font per style, scoped to the window thread. GDI objects are
// deselected after every use and released when the message loop exits.
#[derive(Default)]
struct Fonts(Vec<(i32, bool, HFONT)>);
impl Drop for Fonts {
    fn drop(&mut self) {
        for (_, _, font) in self.0.drain(..) {
            unsafe {
                DeleteObject(font);
            }
        }
    }
}
thread_local! {static FONTS:RefCell<Fonts>=RefCell::new(Fonts::default());}
struct Canvas(HDC);
impl Canvas {
    fn rect(&self, a: Area, r: i32, c: u32) {
        unsafe {
            let brush = CreateSolidBrush(rgb(c));
            if brush.is_null() {
                return;
            }
            if r == 0 {
                FillRect(self.0, &a.rect(), brush);
            } else {
                let prev = SelectObject(self.0, brush);
                let pen = SelectObject(self.0, GetStockObject(NULL_PEN));
                RoundRect(self.0, a.0, a.1, a.0 + a.2 + 1, a.1 + a.3 + 1, r * 2, r * 2);
                SelectObject(self.0, prev);
                SelectObject(self.0, pen);
            }
            DeleteObject(brush);
        }
    }
    fn text(&self, a: Area, size: i32, bold: bool, c: u32, center: bool, s: &str) {
        unsafe {
            let font = FONTS.with(|fonts| {
                let mut fonts = fonts.borrow_mut();
                if let Some((_, _, f)) = fonts
                    .0
                    .iter()
                    .find(|&&(px, weight, _)| px == size && weight == bold)
                {
                    return *f;
                }
                let created = CreateFontW(
                    -size,
                    0,
                    0,
                    0,
                    if bold { 600 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    w!("Segoe UI"),
                );
                if !created.is_null() {
                    fonts.0.push((size, bold, created));
                }
                created
            });
            if font.is_null() {
                return;
            }
            let prev = SelectObject(self.0, font);
            SetTextColor(self.0, rgb(c));
            let mut stack = [0u16; 160];
            let heap;
            let text: &[u16] = if s.len() <= stack.len() {
                let mut len = 0;
                for unit in s.encode_utf16() {
                    stack[len] = unit;
                    len += 1;
                }
                &stack[..len]
            } else {
                heap = s.encode_utf16().collect::<Vec<_>>();
                &heap
            };
            if !text.is_empty() {
                DrawTextW(
                    self.0,
                    text.as_ptr(),
                    text.len() as i32,
                    &mut a.rect(),
                    DT_SINGLELINE
                        | DT_VCENTER
                        | DT_NOPREFIX
                        | DT_END_ELLIPSIS
                        | if center { DT_CENTER } else { 0 },
                );
            }
            SelectObject(self.0, prev);
        }
    }
    fn line(&self, c: u32, points: &[POINT]) {
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, rgb(c));
            if pen.is_null() {
                return;
            }
            let prev = SelectObject(self.0, pen);
            Polyline(self.0, points.as_ptr(), points.len() as i32);
            SelectObject(self.0, prev);
            DeleteObject(pen);
        }
    }
    fn monitor(&self, x: i32, y: i32, c: u32, bg: u32) {
        self.rect(Area(x, y, 19, 13), 3, c);
        self.rect(Area(x + 2, y + 2, 15, 9), 1, bg);
        self.rect(Area(x + 8, y + 13, 3, 3), 0, c);
        self.rect(Area(x + 4, y + 16, 11, 1), 0, c);
    }
    fn draw(&self, app: &App, dirty: RECT) {
        let screen = app.screen();
        let c = &screen.catalog;
        let intersects = |y, h| dirty.top < y + h && dirty.bottom > y;
        self.rect(Area(0, dirty.top, W, dirty.bottom - dirty.top), 0, BG);
        if intersects(58, 100) {
            static ART: &[u8; 816 * 100 * 4] = include_bytes!("winter.bgra");
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 816,
                    biHeight: -100,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            unsafe {
                SetDIBitsToDevice(
                    self.0,
                    24,
                    58,
                    816,
                    100,
                    0,
                    0,
                    0,
                    100,
                    ART.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                );
            }
            self.rect(
                Area(47, 82, 8, 8),
                4,
                if screen.before.is_some() { MINT } else { SOFT },
            );
            let label = if screen.primary {
                "ОСНОВНОЙ ЭКРАН"
            } else {
                "ТЕКУЩИЙ РЕЖИМ"
            };
            self.text(Area(65, 74, 359, 24), 13, true, 0xb3d4df, false, label);
            if let Some(m) = screen.before {
                let size = format!("{} × {}", m.0, m.1);
                let x = if size.chars().count() > 11 { 295 } else { 262 };
                self.text(Area(44, 93, x - 46, 48), 34, true, WHITE, false, &size);
                self.rect(Area(x, 102, 108, 30), 10, 0x22494b);
                self.text(Area(x, 102, 108, 30), 16, true, MINT, true, &m.rate());
            } else {
                self.text(
                    Area(44, 93, 380, 44),
                    24,
                    true,
                    WHITE,
                    false,
                    "Режим недоступен",
                );
            }
        }
        if intersects(164, 70) {
            self.text(
                Area(635, 164, 116, 36),
                15,
                true,
                SOFT,
                true,
                &format!("{} / {}", c.page + 1, c.page_count()),
            );
            self.text(Area(73, 202, 190, 32), 14, true, SOFT, false, "Разрешение");
            self.text(Area(324, 202, 120, 32), 14, true, SOFT, true, "Формат");
            self.text(Area(687, 202, 145, 32), 14, true, SOFT, true, "Частота");
        }
        if c.page_rows().next().is_none() {
            self.text(
                Area(24, 324, 816, 48),
                17,
                true,
                SOFT,
                true,
                if c.starred {
                    "Нажмите ☆ рядом с разрешением, чтобы добавить его сюда"
                } else {
                    "Нет доступных режимов"
                },
            );
        }
        for (i, row) in c.page_rows().enumerate() {
            let y = 234 + i as i32 * 36;
            if !intersects(y, 36) {
                continue;
            }
            let active = app
                .controls
                .iter()
                .any(|(_, a)| matches!(a,Action::Rates(j,m) if *j==i && Some(*m)==screen.before));
            let hot = matches!(app.hover,Some(Action::Apply(m)) if row.modes.contains(&m));
            let focus = app.focus.is_some_and(|m| row.modes.contains(&m));
            self.rect(
                Area(24, y, 816, 35),
                8,
                if hot || focus {
                    0x265348
                } else if active {
                    0x164337
                } else if i % 2 == 0 {
                    0x152528
                } else {
                    0x121f23
                },
            );
            let fg = if active { MINT } else { WHITE };
            self.text(Area(74, y, 211, 35), 17, true, fg, false, &row.label);
            self.text(Area(324, y, 120, 35), 15, false, SOFT, true, &row.ratio);
            if active {
                self.text(Area(485, y, 105, 35), 15, true, MINT, true, "✓");
            }
            if row.modes.is_empty() {
                self.text(Area(690, y, 140, 35), 14, false, SOFT, true, "—");
            }
        }
        for &(a, action) in &app.controls {
            if !intersects(a.1 - 2, a.3 + 4) {
                continue;
            }
            let hot = app.hover == Some(action);
            let tile = if hot { 0x33514f } else { TILE };
            match action {
                Action::Monitor(i) => {
                    let current = i == app.index;
                    let bg = if current { 0x1a473c } else { tile };
                    let fg = if current { MINT } else { WHITE };
                    self.rect(a, 10, bg);
                    self.monitor(a.0 + 13, a.1 + 10, fg, bg);
                    self.text(
                        Area(a.0 + 42, a.1, a.2 - 48, a.3),
                        15,
                        true,
                        fg,
                        false,
                        &app.screens[i].title,
                    );
                }
                Action::Refresh | Action::Undo | Action::Settings | Action::Prev | Action::Next => {
                    let undo = action == Action::Undo;
                    let fg = if undo && app.history.is_none() {
                        SOFT
                    } else if action == Action::Settings && !app.global {
                        0xffce73
                    } else {
                        WHITE
                    };
                    self.rect(
                        a,
                        10,
                        if undo && app.history.is_some() {
                            if hot { 0xd3394a } else { 0xab273c }
                        } else {
                            tile
                        },
                    );
                    self.text(
                        a,
                        22,
                        true,
                        fg,
                        true,
                        match action {
                            Action::Refresh => "↻",
                            Action::Undo => "↶",
                            Action::Settings => "⚙",
                            Action::Prev => "‹",
                            _ => "›",
                        },
                    );
                }
                Action::All | Action::Starred | Action::Custom => {
                    let on = action
                        == if c.starred {
                            Action::Starred
                        } else {
                            Action::All
                        };
                    self.rect(a, 10, if on { 0x235143 } else { tile });
                    self.text(
                        a,
                        15,
                        true,
                        if on {
                            MINT
                        } else if action == Action::Custom {
                            0xffd38a
                        } else {
                            WHITE
                        },
                        true,
                        match action {
                            Action::All => "Все",
                            Action::Starred => "★  Избранное",
                            _ => "+   Разрешение",
                        },
                    );
                }
                Action::Favorite(size) => {
                    let on = c.starred_size(size);
                    self.text(
                        a,
                        20,
                        false,
                        if on || hot { 0xffca72 } else { 0x88a6a2 },
                        true,
                        if on { "★" } else { "☆" },
                    );
                }
                Action::Rates(i, m) => {
                    let selected = app.panel == Some(Panel::Rates(i));
                    self.rect(a, 8, if selected { 0x316252 } else { tile });
                    self.text(
                        Area(a.0, a.1, 110, a.3),
                        16,
                        true,
                        if Some(m) == screen.before {
                            MINT
                        } else {
                            WHITE
                        },
                        true,
                        &m.rate(),
                    );
                    let x = a.0 + 122;
                    let y = a.1 + 13;
                    self.line(
                        SOFT,
                        &[
                            POINT { x: x - 5, y },
                            POINT { x, y: y + 5 },
                            POINT { x: x + 5, y },
                        ],
                    );
                }
                _ => {}
            }
        }
        if intersects(523, 33) {
            let hint = match app.hover {
                Some(Action::Undo) => app.history.map_or_else(
                    || "Нет предыдущего режима".into(),
                    |(_, p)| {
                        format!(
                            "Вернуть {} × {}   ·   {}   ·   {}",
                            p.previous.0,
                            p.previous.1,
                            p.previous.rate(),
                            app.shortcut.label()
                        )
                    },
                ),
                Some(Action::Refresh) => "Обновить   ·   F5".into(),
                Some(Action::Settings) => {
                    format!("Сочетание для возврата   ·   {}", app.shortcut.label())
                }
                _ if !app.status.is_empty() => app.status.clone(),
                _ if !app.global => "Сочетание недоступно. Выберите другое в настройках.".into(),
                _ => String::new(),
            };
            if !hint.is_empty() {
                self.text(Area(24, 522, 816, 32), 14, false, 0xffd38a, true, &hint);
            }
        }
        if let Some(panel) = app.panel {
            let a = app.popup();
            let Area(x, y, w, h) = a;
            self.rect(Area(x - 3, y - 3, w + 6, h + 7), 14, 0x091215);
            self.rect(a, 13, 0x47746a);
            self.rect(Area(x + 1, y + 1, w - 2, h - 2), 12, 0x152a2d);
            match panel {
                Panel::Rates(i) => {
                    if let Some(row) = c.page_rows().nth(i) {
                        self.text(
                            Area(x + 13, y + 4, w - 54, 34),
                            15,
                            true,
                            MINT,
                            false,
                            &row.label,
                        );
                        let len = row.modes.len();
                        if len > VISIBLE {
                            let thumb = (76 * VISIBLE / len).max(9) as i32;
                            let top = y
                                + 84
                                + ((76 - thumb) as usize * app.offset / (len - VISIBLE)) as i32;
                            self.rect(Area(x + 193, y + 84, 4, 76), 2, TILE);
                            self.rect(Area(x + 193, top, 4, thumb), 2, MINT);
                        }
                    }
                }
                Panel::Custom => {
                    self.text(
                        Area(x + 17, y + 6, w - 64, 40),
                        19,
                        true,
                        WHITE,
                        false,
                        "Своё разрешение",
                    );
                    for (j, label) in ["Ширина", "Высота", "Частота, Гц"].iter().enumerate()
                    {
                        self.text(
                            Area(x + 18 + 154 * j as i32, y + 48, 144, 28),
                            14,
                            true,
                            SOFT,
                            false,
                            label,
                        );
                    }
                }
                Panel::Settings => {
                    self.text(
                        Area(x + 17, y + 6, w - 64, 40),
                        18,
                        true,
                        WHITE,
                        false,
                        "Возврат предыдущего режима",
                    );
                    self.text(
                        Area(x + 17, y + 45, w - 34, 26),
                        14,
                        false,
                        SOFT,
                        false,
                        "Нажмите два из Ctrl, Alt, Shift и букву или цифру",
                    );
                    self.rect(Area(x + 17, y + 81, w - 34, 54), 9, BG);
                    self.text(
                        Area(x + 17, y + 81, w - 34, 54),
                        21,
                        true,
                        MINT,
                        true,
                        &app.pending.unwrap_or(app.shortcut).label(),
                    );
                }
            }
            for &(b, action) in &app.overlay {
                let hot = app.hover == Some(action);
                let tile = if hot { 0x35544f } else { TILE };
                match action {
                    Action::Close => {
                        self.text(b, 22, false, if hot { WHITE } else { SOFT }, true, "×")
                    }
                    Action::Pick(m) => {
                        let on = Some(m) == screen.before;
                        self.rect(b, 7, if on { MINT } else { tile });
                        self.text(b, 15, true, if on { BG } else { WHITE }, true, &m.rate());
                    }
                    Action::Scroll(d) => {
                        self.rect(b, 6, tile);
                        self.text(b, 16, true, MINT, true, if d { "▼" } else { "▲" });
                    }
                    Action::Field(i) => {
                        self.rect(b, 8, if app.field == i { MINT } else { tile });
                        self.rect(Area(b.0 + 1, b.1 + 1, b.2 - 2, b.3 - 2), 7, BG);
                        let empty = app.fields[i].is_empty();
                        let label = if empty {
                            if panel == Panel::Custom {
                                "—"
                            } else {
                                "Свои Гц"
                            }
                        } else {
                            &app.fields[i]
                        };
                        self.text(b, 16, true, if empty { SOFT } else { WHITE }, true, label);
                    }
                    Action::Save => {
                        self.rect(b, 8, if hot { 0x9bf9d0 } else { MINT });
                        self.text(
                            b,
                            16,
                            true,
                            BG,
                            true,
                            match panel {
                                Panel::Custom => "Добавить",
                                Panel::Settings => "Сохранить",
                                _ => "✓",
                            },
                        );
                    }
                    _ => {}
                }
            }
        }
    }
}
// Reuse the window bitmap and repaint only affected bands.
struct Buffer {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}
impl Buffer {
    fn new(dst: HDC) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(dst);
            if dc.is_null() {
                return None;
            }
            let bmp = CreateCompatibleBitmap(dst, W, H);
            let old = if bmp.is_null() {
                null_mut()
            } else {
                SelectObject(dc, bmp)
            };
            if old.is_null() {
                DeleteDC(dc);
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                return None;
            }
            SetBkMode(dc, TRANSPARENT as i32);
            Some(Self { dc, bmp, old })
        }
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
thread_local! {static BUFFER:RefCell<Option<Buffer>>=const{RefCell::new(None)};}
unsafe fn paint(hwnd: HWND, app: &App) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dst = BeginPaint(hwnd, &mut ps);
        if dst.is_null() {
            return;
        }
        let r = ps.rcPaint;
        BUFFER.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = Buffer::new(dst);
            }
            if let Some(buf) = slot.as_ref() {
                Canvas(buf.dc).draw(app, r);
                if BitBlt(
                    dst,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    buf.dc,
                    r.left,
                    r.top,
                    SRCCOPY,
                ) != 0
                {
                    return;
                }
                *slot = None;
            }
            SetBkMode(dst, TRANSPARENT as i32);
            Canvas(dst).draw(app, r);
        });
        EndPaint(hwnd, &ps);
    }
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, key: WPARAM, param: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_QUERYENDSESSION {
            return 1;
        }
        // Do not intercept unrelated hardware events such as removal queries.
        if msg == WM_DEVICECHANGE && key != DBT_DEVNODES_CHANGED as usize {
            return DefWindowProcW(hwnd, msg, key, param);
        }
        if msg == WM_DESTROY {
            APP.with(|cell| {
                if let Ok(mut state) = cell.try_borrow_mut()
                    && let Some(app) = state.as_mut()
                    && app.global
                {
                    UnregisterHotKey(hwnd, app.hot_id as i32);
                    app.global = false;
                }
            });
            PostQuitMessage(0);
            return 0;
        }
        let handled = APP.with(|cell| {
            let Ok(mut state) = cell.try_borrow_mut() else {
                // USER32 can re-enter this procedure during a synchronous mode set.
                if msg == WM_DISPLAYCHANGE || msg == WM_DEVICECHANGE {
                    PENDING.set(
                        PENDING
                            .get()
                            .max(if msg == WM_DEVICECHANGE { 2 } else { 1 }),
                    );
                }
                return false;
            };
            let Some(app) = state.as_mut() else {
                return false;
            };
            match msg {
                WM_DISPLAYCHANGE | WM_DEVICECHANGE => {
                    if app.display_event(msg == WM_DEVICECHANGE) {
                        InvalidateRect(hwnd, null(), 0);
                    }
                    true
                }
                WM_PAINT => {
                    paint(hwnd, app);
                    true
                }
                WM_KILLFOCUS | WM_CAPTURECHANGED | WM_CANCELMODE => {
                    if app.panel.is_some() {
                        app.clear();
                        app.wheel = 0;
                        app.layout();
                    }
                    app.click.0 = None;
                    app.hover = None;
                    InvalidateRect(hwnd, null(), 0);
                    false
                }
                _ => {
                    let used = app.input(hwnd, msg, key, param);
                    let pending = PENDING.replace(0);
                    let refreshed = pending > 0 && app.display_event(pending == 2);
                    if refreshed || (used && !matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN)) {
                        InvalidateRect(hwnd, null(), 0);
                    }
                    used
                }
            }
        });
        if handled {
            return 0;
        }
        DefWindowProcW(hwnd, msg, key, param)
    }
}
fn main() {
    APP.set(Some(App::new(snapshot())));
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = w!("ResolutionSwitch071");
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            hInstance: instance,
            lpszClassName: name,
            lpfnWndProc: Some(window),
            hIcon: LoadIconW(instance, 101usize as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: W,
            bottom: H,
        };
        if instance.is_null()
            || RegisterClassW(&class) == 0
            || AdjustWindowRect(&mut r, style, 0) == 0
        {
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            name,
            w!("Resolution Switch"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            r.right - r.left,
            r.bottom - r.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        APP.with(|cell| {
            if let Some(app) = cell.borrow_mut().as_mut() {
                app.global = register(hwnd, app.hot_id, app.shortcut);
            }
        });
        let dark = 1i32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark as *const i32).cast(),
            4,
        );
        ShowWindow(hwnd, SW_SHOWNORMAL);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        BUFFER.set(None);
        FONTS.set(Fonts::default());
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    fn fake() -> Screen {
        Screen {
            device: None,
            primary: false,
            title: "Test".into(),
            before: None,
            catalog: Catalog::new(
                (1..=18).flat_map(|w| (60..68).map(move |hz| Mode(1000 + w, 900, hz))),
            ),
        }
    }
    fn click(app: &mut App, x: i32, y: i32) {
        let point = (x | (y << 16)) as isize;
        app.input(null_mut(), WM_LBUTTONDOWN, 0, point);
        app.input(null_mut(), WM_LBUTTONUP, 0, point);
    }

    fn wheel(app: &mut App, delta: i16) {
        app.input(null_mut(), WM_MOUSEWHEEL, (delta as u16 as usize) << 16, 0);
    }
    #[test]
    fn wheel_stays_on_display() {
        let mut app = App::new(vec![fake(), fake()]);
        for n in [0, 0, 0, 1] {
            wheel(&mut app, -30);
            assert_eq!(app.screen().catalog.page, n);
        }
        wheel(&mut app, -2400);
        assert_eq!((app.index, app.screen().catalog.page), (0, 2));
        click(&mut app, 280, 25);
        wheel(&mut app, 2400);
        assert_eq!((app.index, app.screen().catalog.page), (1, 0));
    }
    #[test]
    fn dropdown_scrolls_by_one_and_never_switches() {
        let mut s = fake();
        s.catalog = Catalog::new((60..137).map(|hz| Mode(1920, 1080, hz)));
        let mut app = App::new(vec![s, fake()]);
        click(&mut app, 711, 250);
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..77 {
            assert_eq!(app.offset, n.min(72));
            for &(a, act) in &app.overlay {
                assert!(a.0 + a.2 <= W && a.1 + a.3 < H);
                if let Action::Pick(m) = act {
                    seen.insert(m.2);
                }
            }
            wheel(&mut app, -120);
        }
        assert_eq!(seen.len(), 77);
        assert_eq!((app.index, app.screen().catalog.page), (0, 0));
        assert!(app.history.is_none());
        click(&mut app, 100, 250);
        assert!(app.panel.is_none());
    }
    #[test]
    fn last_row_and_double_click() {
        let mut app = App::new(vec![fake()]);
        click(&mut app, 751, 500);
        assert_eq!(app.panel, Some(Panel::Rates(7)));
        let a = app.popup();
        assert!(a.1 + a.3 <= H);
        let pt = 751 | (500 << 16);
        app.input(null_mut(), WM_LBUTTONDBLCLK, 0, pt);
        app.input(null_mut(), WM_LBUTTONUP, 0, pt);
        assert!(app.panel.is_some());
    }
    #[test]
    fn favorites_and_tabs() {
        let mut app = App::new(vec![fake(), fake()]);
        click(&mut app, 44, 250);
        click(&mut app, 156, 182);
        assert_eq!(app.screen().catalog.page_rows().count(), 1);
        click(&mut app, 285, 23);
        assert!(!app.screen().catalog.starred);
        click(&mut app, 65, 23);
        assert!(app.screen().catalog.starred);
    }
    #[test]
    fn custom_input_no_device_cannot_apply() {
        let mut a = App::new(vec![fake()]);
        click(&mut a, 300, 181);
        for key in [49, 48, 56, 48, 9, 49, 48, 56, 48, 9, 50, 52, 48] {
            a.keyboard(key, 0);
        }
        assert_eq!(a.fields, ["1080", "1080", "240"]);
        a.manual();
        assert!(a.history.is_none() && !a.status.is_empty());
    }
    #[test]
    fn typed_rate_is_scoped_to_popup() {
        let mut a = App::new(vec![fake()]);
        click(&mut a, 701, 250);
        a.keyboard(49, 0);
        a.keyboard(52, 0);
        a.keyboard(52, 0);
        assert_eq!(a.fields[0], "144");
        a.keyboard(8, 0);
        assert_eq!(a.fields[0], "14");
        a.act(null_mut(), Action::Close);
        assert!(a.fields[0].is_empty());
    }
    #[test]
    fn shortcut_capture_does_not_trigger_undo() {
        let mut a = App::new(vec![fake()]);
        a.global = true;
        click(&mut a, 817, 31);
        a.keyboard(84, 6);
        assert_eq!(a.pending, Some(Shortcut(6, 84)));
        assert_eq!(a.shortcut, Shortcut::DEFAULT);
        assert!(a.input(null_mut(), WM_HOTKEY, HOTKEY, (82 << 16) | 3));
        assert_eq!(a.panel, Some(Panel::Settings));
        assert!(!a.input(null_mut(), WM_HOTKEY, HOTKEY + 1, (82 << 16) | 3));
        assert!(!a.input(null_mut(), WM_HOTKEY, HOTKEY, (82 << 16) | 7));
        a.act(null_mut(), Action::Close);
        assert!(a.input(null_mut(), WM_HOTKEY, HOTKEY, (82 << 16) | 3));
        assert!(!a.status.is_empty());
    }
    #[test]
    fn plain_row_applies_without_search() {
        let mut a = App::new(vec![fake()]);
        let pt = 100 | (250 << 16);
        assert_eq!(a.hit(pt), Some(Action::Apply(Mode(1018, 900, 67))));
        a.keyboard(40, 0);
        assert_eq!(a.hit(pt), Some(Action::Apply(Mode(1018, 900, 60))));
        assert_eq!(a.keyboard(13, 0), a.hit(pt));
    }
    #[test]
    fn pending_click_cancelled_on_tab_change() {
        let mut app = App::new(vec![fake(), fake()]);
        let pt = 45 | (250 << 16);
        app.input(null_mut(), WM_LBUTTONDOWN, 0, pt);
        app.act(null_mut(), Action::Monitor(1));
        app.layout();
        app.input(null_mut(), WM_LBUTTONUP, 0, pt);
        assert!(!app.screen().catalog.starred_size((1018, 900)));
    }
}
