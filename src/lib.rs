#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

pub const ROWS: usize = 8;
pub const DEVICES: u32 = 64;
pub const MODES: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode(pub u32, pub u32, pub u32);

impl Mode {
    pub fn valid(self) -> bool {
        self.0 > 0 && self.1 > 0 && self.0 <= 65535 && self.1 <= 65535
    }
    pub fn rate(self) -> String {
        match self.2 {
            2..=10000 => format!("{} Гц", self.2),
            _ => "частота неизвестна".into(),
        }
    }
}

pub fn aspect(width: u32, height: u32) -> String {
    if width == 0 || height == 0 {
        return "—".into();
    }
    let (mut a, mut b) = (width, height);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let (w, h) = (width / a, height / a);
    match (w, h) {
        (8, 5) => "16:10".into(),
        (5, 8) => "10:16".into(),
        _ if w > 99 || h > 99 => format!("{:.2}:1", width as f64 / height as f64),
        _ => format!("{w}:{h}"),
    }
}

pub struct Row {
    pub size: (u32, u32),
    pub label: String,
    pub ratio: String,
    pub modes: Vec<Mode>,
    pub preferred: Option<Mode>,
}

/// One catalogue per display. Refilter its row indices without querying Windows.
pub struct Catalog {
    rows: Vec<Row>,
    manual: Vec<Mode>,
    visible: Vec<usize>,
    favorites: BTreeSet<(u32, u32)>,
    pub starred: bool,
    pub page: usize,
}
impl Catalog {
    pub fn new(modes: impl Iterator<Item = Mode>) -> Self {
        let mut groups = BTreeMap::<_, BTreeSet<_>>::new();
        for m in modes.take(MODES as usize).filter(|m| m.valid()) {
            let rates = groups.entry((m.0, m.1)).or_default();
            if (2..=10000).contains(&m.2) {
                rates.insert(m.2);
            }
        }
        let mut rows = vec![];
        for ((w, h), rates) in groups.into_iter().rev() {
            rows.push(Row {
                size: (w, h),
                label: format!("{w} × {h}"),
                ratio: aspect(w, h),
                modes: rates.iter().map(|hz| Mode(w, h, *hz)).collect(),
                preferred: None,
            });
        }
        Self {
            visible: (0..rows.len()).collect(),
            rows,
            manual: vec![],
            favorites: BTreeSet::new(),
            starred: false,
            page: 0,
        }
    }
    // Only admit a manual mode after the caller verifies the driver and both modes.
    pub fn add_checked(&mut self, m: Mode, check: impl FnOnce(Mode) -> bool) -> bool {
        if !m.valid() || !(2..=10000).contains(&m.2) || !check(m) {
            return false;
        }
        let size = (m.0, m.1);
        let idx = self.rows.iter().position(|r| r.size == size);
        if !self.all_modes().any(|x| x == m) && self.all_modes().count() >= MODES as usize {
            return false;
        }
        let i = if let Some(i) = idx {
            i
        } else {
            self.rows.insert(
                0,
                Row {
                    size,
                    label: format!("{} × {}", m.0, m.1),
                    ratio: aspect(m.0, m.1),
                    modes: vec![],
                    preferred: None,
                },
            );
            0
        };
        let r = &mut self.rows[i];
        if let Err(at) = r.modes.binary_search_by_key(&m.2, |x| x.2) {
            r.modes.insert(at, m);
            self.manual.push(m);
        }
        r.preferred = Some(m);
        if self.starred && !self.favorites.contains(&size) {
            self.starred = false;
        }
        self.filter();
        self.page = self.visible.iter().position(|n| *n == i).unwrap_or(0) / ROWS;
        true
    }
    pub fn prefer(&mut self, m: Mode) {
        if let Some(row) = self
            .rows
            .iter_mut()
            .find(|r| r.size == (m.0, m.1) && r.modes.contains(&m))
        {
            row.preferred = Some(m);
        }
    }
    pub fn all_modes(&self) -> impl Iterator<Item = Mode> + '_ {
        self.rows.iter().flat_map(|r| r.modes.iter().copied())
    }
    pub fn page_count(&self) -> usize {
        self.visible.len().div_ceil(ROWS).max(1)
    }
    pub fn page_rows(&self) -> impl Iterator<Item = &Row> {
        self.visible
            .iter()
            .skip(self.page * ROWS)
            .take(ROWS)
            .map(|i| &self.rows[*i])
    }
    pub fn starred_size(&self, size: (u32, u32)) -> bool {
        self.favorites.contains(&size)
    }
    pub fn toggle(&mut self, size: (u32, u32)) {
        if !self.favorites.remove(&size) {
            self.favorites.insert(size);
        }
        if self.starred {
            self.filter();
        }
    }
    pub fn restore_manual(&mut self, old: &Self, mut test: impl FnMut(Mode) -> bool) {
        for &m in &old.manual {
            if !self.all_modes().any(|x| x == m) {
                self.add_checked(m, &mut test);
            }
        }
    }
    pub fn inherit(&mut self, old: &Self) {
        self.favorites = old.favorites.clone();
        for row in &old.rows {
            if let Some(m) = row.preferred
                && let Some(new) = self
                    .rows
                    .iter_mut()
                    .find(|r| r.size == row.size && r.modes.contains(&m))
            {
                new.preferred = Some(m);
            }
        }
        self.starred = old.starred;
        self.page = old.page;
        self.filter();
    }
    pub fn filter(&mut self) {
        self.visible.clear();
        self.visible.extend(
            self.rows
                .iter()
                .enumerate()
                .filter(|(_, r)| !self.starred || self.favorites.contains(&r.size))
                .map(|(i, _)| i),
        );
        self.page = self.page.min(self.page_count() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: Mode = Mode(1920, 1080, 240);
    const B: Mode = Mode(1280, 720, 60);
    #[test]
    fn empty_and_invalid() {
        let c = Catalog::new([Mode(0, 1, 60), Mode(u32::MAX, 1, 60)].into_iter());
        assert_eq!(c.page_count(), 1);
        assert_eq!(c.page_rows().count(), 0);
    }
    #[test]
    fn skip_unknown_rates() {
        let c = Catalog::new([Mode(1, 1, 0), Mode(1, 1, 1), Mode(1, 1, u32::MAX)].into_iter());
        assert_eq!(c.all_modes().count(), 0);
        assert_eq!(c.page_rows().count(), 1);
    }
    #[test]
    fn groups_are_sorted_and_unique() {
        let c = Catalog::new([A, B, Mode(1920, 1080, 60), A].into_iter());
        assert_eq!(
            c.page_rows().next().unwrap().modes,
            [Mode(1920, 1080, 60), A]
        );
        assert_eq!(c.page_rows().count(), 2);
    }
    #[test]
    fn paging_limits_input() {
        let c = Catalog::new((1..).map(|w| Mode(w, 1080, 240)));
        assert_eq!(c.all_modes().count(), MODES as usize);
        assert_eq!(c.page_rows().count(), ROWS);
    }
    #[test]
    fn hidden_mode_remains_available_for_undo() {
        let mut c = Catalog::new([A, B].into_iter());
        c.toggle((1280, 720));
        c.starred = true;
        c.filter();
        assert_eq!(c.page_rows().count(), 1);
        assert!(selectable(B, A, c.all_modes()));
        c.toggle((1280, 720));
        c.toggle((1920, 1080));
        c.filter();
        assert_eq!(c.page_rows().next().unwrap().modes, [A]);
    }
    #[test]
    fn filters_and_refresh_clamp_page() {
        let mut c = Catalog::new((1..=32).map(|w| Mode(w, 9, 60)));
        c.page = 3;
        c.toggle((1, 9));
        c.starred = true;
        c.filter();
        assert_eq!(c.page, 0);
        let mut fresh = Catalog::new([Mode(1, 9, 60), B].into_iter());
        fresh.inherit(&c);
        assert_eq!(fresh.page_rows().count(), 1);
        fresh.toggle((1, 9));
        assert_eq!(fresh.page_rows().count(), 0);
    }
    #[test]
    fn ratios() {
        assert_eq!(aspect(1920, 1080), "16:9");
        assert_eq!(aspect(1920, 1200), "16:10");
        assert_eq!(aspect(1080, 1080), "1:1");
    }
    #[test]
    fn reversible_pair_does_not_enumerate_driver_again() {
        use std::cell::Cell;
        let reads = Cell::new(0);
        let c = Catalog::new([A, B].into_iter().inspect(|_| reads.set(reads.get() + 1)));
        let mode = Cell::new(A);
        for _ in 0..1000 {
            let target = if mode.get() == A { B } else { A };
            switch(
                mode.get(),
                target,
                c.all_modes(),
                || Some(mode.get()),
                |m, test| {
                    if !test {
                        mode.set(m);
                    }
                    true
                },
            )
            .unwrap();
        }
        assert_eq!(reads.get(), 2);
        assert_eq!(mode.get(), A);
    }
}

pub fn selectable(before: Mode, requested: Mode, available: impl Iterator<Item = Mode>) -> bool {
    before.valid()
        && requested.valid()
        && before != requested
        && (2..=10000).contains(&before.2)
        && (2..=10000).contains(&requested.2)
        && available.take(MODES as usize).any(|m| m == requested)
}

/// Result of a conditional rollback. Never rewrite an unrelated mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rollback {
    Restored,
    ChangedElsewhere,
    Unavailable,
    Failed,
}

pub fn rollback(
    original: Mode,
    expected: Mode,
    current: impl Fn() -> Option<Mode>,
    set: impl FnOnce(Mode) -> bool,
) -> Rollback {
    match current() {
        None => Rollback::Unavailable,
        Some(mode) if mode == original => Rollback::Restored,
        Some(mode) if mode != expected => Rollback::ChangedElsewhere,
        Some(_) => {
            if set(original) && current() == Some(original) {
                Rollback::Restored
            } else {
                Rollback::Failed
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swap {
    pub previous: Mode,
    pub active: Mode,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Stale,
    Rejected,
    Unverified,
    Recovered,
}

/// Perform no more than one requested change. Recover only from a failed
/// operation that actually left the requested mode active.
pub fn switch(
    old: Mode,
    new: Mode,
    available: impl Iterator<Item = Mode>,
    read: impl Fn() -> Option<Mode>,
    change: impl Fn(Mode, bool) -> bool,
) -> Result<Swap, Failure> {
    if read() != Some(old) || !selectable(old, new, available) {
        return Err(Failure::Stale);
    }
    if !change(old, true) || !change(new, true) {
        return Err(Failure::Rejected);
    }
    if read() != Some(old) {
        return Err(Failure::Stale);
    }
    let applied = change(new, false);
    let actual = read();
    if applied && actual == Some(new) {
        return Ok(Swap {
            previous: old,
            active: new,
        });
    }
    if actual == Some(old) {
        return Err(Failure::Rejected);
    }
    if rollback(old, new, read, |m| change(m, false)) == Rollback::Restored {
        Err(Failure::Recovered)
    } else {
        Err(Failure::Unverified)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shortcut(pub u32, pub u32);
impl Shortcut {
    pub const DEFAULT: Self = Self(3, 82);
    pub fn valid(self) -> bool {
        matches!(self.0, 3 | 5 | 6 | 7) && matches!(self.1,48..=57|65..=90)
    }
    pub fn label(self) -> String {
        format!(
            "{}{}{}{}",
            if self.0 & 2 != 0 { "Ctrl + " } else { "" },
            if self.0 & 1 != 0 { "Alt + " } else { "" },
            if self.0 & 4 != 0 { "Shift + " } else { "" },
            self.1 as u8 as char
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Monitor(usize),
    Prev,
    Next,
    Refresh,
    Undo,
    Rates(usize, Mode),
    Settings,
    Custom,
    Close,
    Field(usize),
    Save,
    Scroll(bool),
    Pick(Mode),
    Apply(Mode),
    Favorite((u32, u32)),
    All,
    Starred,
}
#[derive(Default)]
pub struct Click(pub Option<Action>);
impl Click {
    pub fn release(&mut self, over: Option<Action>) -> Option<Action> {
        self.0.take().filter(|a| Some(*a) == over)
    }
}

#[cfg(test)]
mod switching {
    use super::*;
    const A: Mode = Mode(2560, 1440, 240);
    const B: Mode = Mode(1920, 1080, 144);
    #[test]
    fn accepts_enumerated_mode() {
        assert!(selectable(A, B, [A, B].into_iter()));
    }
    #[test]
    fn rejects_wrong_frequency() {
        assert!(!selectable(A, B, [Mode(1920, 1080, 60)].into_iter()));
    }
    #[test]
    fn rejects_same_or_undefined() {
        assert!(!selectable(A, A, [A].into_iter()));
        assert!(!selectable(Mode(1, 1, 0), B, [B].into_iter()));
    }
    #[test]
    fn many_rates_stay_in_one_row() {
        let c = Catalog::new((60..130).map(|hz| Mode(1920, 1080, hz)));
        assert_eq!(c.page_rows().count(), 1);
        assert_eq!(
            c.page_rows().next().unwrap().modes[69],
            Mode(1920, 1080, 129)
        );
    }

    const C: Mode = Mode(1680, 1050, 60);
    #[test]
    fn rollback_restores_only_our_mode() {
        let mode = std::cell::Cell::new(B);
        let result = rollback(
            A,
            B,
            || Some(mode.get()),
            |m| {
                mode.set(m);
                true
            },
        );
        assert_eq!(result, Rollback::Restored);
        assert_eq!(mode.get(), A);
    }

    #[test]
    fn rollback_skips_already_restored_or_missing_display() {
        for (current, expected) in [(Some(A), Rollback::Restored), (None, Rollback::Unavailable)] {
            assert_eq!(
                rollback(A, B, || current, |_| panic!("unexpected write")),
                expected
            );
        }
    }

    #[test]
    fn external_mode_is_preserved_on_failure() {
        assert_eq!(
            rollback(A, B, || Some(C), |_| panic!("overwrote newer mode")),
            Rollback::ChangedElsewhere
        );
    }

    #[test]
    fn rejected_or_ineffective_restore_is_reported() {
        for success in [true, false] {
            assert_eq!(rollback(A, B, || Some(B), |_| success), Rollback::Failed);
        }
    }

    #[test]
    fn immediate_and_reversible() {
        use std::cell::{Cell, RefCell};
        let m = Cell::new(A);
        let calls = RefCell::new(vec![]);
        let change = |target, test: bool| {
            calls.borrow_mut().push((target, test));
            if !test {
                m.set(target);
            }
            true
        };
        let read = || Some(m.get());
        let first = switch(A, B, [B].into_iter(), read, change).unwrap();
        assert_eq!(m.get(), B);
        assert_eq!(*calls.borrow(), [(A, true), (B, true), (B, false)]);
        let back = switch(first.active, first.previous, [A].into_iter(), read, change).unwrap();
        assert_eq!(m.get(), A);
        assert_eq!(
            back,
            Swap {
                previous: B,
                active: A
            }
        );
    }
    #[test]
    fn third_mode_blocks_undo() {
        assert_eq!(
            switch(B, A, [A].into_iter(), || Some(C), |_, _| panic!()),
            Err(Failure::Stale)
        );
    }
    #[test]
    fn external_change_during_test_is_preserved() {
        let mode = std::cell::Cell::new(A);
        assert_eq!(
            switch(
                A,
                B,
                [B].into_iter(),
                || Some(mode.get()),
                |_, test| {
                    assert!(test);
                    mode.set(C);
                    true
                }
            ),
            Err(Failure::Stale)
        );
    }
    #[test]
    fn driver_refusal_does_not_apply() {
        assert_eq!(
            switch(
                A,
                B,
                [B].into_iter(),
                || Some(A),
                |_, test| {
                    assert!(test);
                    false
                }
            ),
            Err(Failure::Rejected)
        );
    }
    #[test]
    fn failure_after_partial_switch_recovers() {
        let mode = std::cell::Cell::new(A);
        assert_eq!(
            switch(
                A,
                B,
                [B].into_iter(),
                || Some(mode.get()),
                |m, test| {
                    if test {
                        return true;
                    }
                    mode.set(m);
                    m == A
                }
            ),
            Err(Failure::Recovered)
        );
        assert_eq!(mode.get(), A);
    }
    #[test]
    fn shortcut_restrictions() {
        assert!(Shortcut::DEFAULT.valid());
        assert!(Shortcut(6, 49).valid());
        for s in [
            Shortcut(1, 82),
            Shortcut(8, 82),
            Shortcut(3, 13),
            Shortcut(2, 65),
        ] {
            assert!(!s.valid());
        }
    }
    #[test]
    fn custom_requires_acceptance_and_deduplicates() {
        let mut c = Catalog::new([A].into_iter());
        assert!(!c.add_checked(B, |_| false));
        assert!(!c.add_checked(Mode(0, 900, 144), |_| panic!()));
        assert!(!c.add_checked(Mode(800, 900, 1), |_| panic!()));
        assert_eq!(c.all_modes().count(), 1);
        for m in [B, B, Mode(1280, 720, 137)] {
            assert!(c.add_checked(m, |_| true));
        }
        assert_eq!(c.all_modes().count(), 3);
        assert_eq!(
            c.page_rows().next().unwrap().preferred,
            Some(Mode(1280, 720, 137))
        );
    }
    #[test]
    fn refresh_only_retains_revalidated_manual_modes() {
        let mut a = Catalog::new([A].into_iter());
        a.add_checked(B, |_| true);
        a.add_checked(C, |_| true);
        let mut b = Catalog::new([A].into_iter());
        b.restore_manual(&a, |m| m == B);
        b.inherit(&a);
        assert!(b.all_modes().any(|m| m == B));
        assert!(!b.all_modes().any(|m| m == C));
    }
    #[test]
    fn click_is_paired_and_consumed() {
        let mut click = Click::default();
        let a = Some(Action::Apply(A));
        assert_eq!(click.release(a), None);
        click.0 = a;
        assert_eq!(click.release(Some(Action::Apply(B))), None);
        click.0 = a;
        assert_eq!(click.release(a), a);
        assert_eq!(click.release(a), None);
    }
}
