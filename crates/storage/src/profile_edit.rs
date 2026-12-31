//! Changes of a profile that touch more than one place in it. Panels, charts and screens refer to
//! each other by number, so a removed one takes its references along.

use crate::StoreError;
use crate::profile::{
    MadeFrom, PanelCharts, PanelContent, PanelFrame, PanelSide, Profile, ProfilePanel,
    ProfileScreen, ProfileSlot,
};

/// Smaller panels cannot be caught with the mouse.
const LEAST_PART: f64 = 0.03;

impl Profile {
    /// How many charts the user chooses. They stand before the made ones.
    pub fn chosen_count(&self) -> usize {
        self.slots
            .iter()
            .take_while(|s| s.made_from.is_none())
            .count()
    }

    /// A chart for the user to choose goes before those the profile makes; a made one goes last.
    pub fn add_slot(&mut self, slot: ProfileSlot) {
        let place = if slot.made_from.is_some() {
            self.slots.len()
        } else {
            self.chosen_count()
        };
        self.renumber_slots(|s| Some(if s as usize >= place { s + 1 } else { s }));
        self.slots.insert(place, slot);
    }

    /// The charts made from the removed one go as well, and those made from them.
    pub fn remove_slot(&mut self, slot: u32) -> Result<(), StoreError> {
        let mut is_kept: Vec<bool> = Vec::with_capacity(self.slots.len());
        for (place, item) in self.slots.iter().enumerate() {
            let has = |s: &u32| is_kept.get(*s as usize).copied().unwrap_or(false);
            let is_whole = match &item.made_from {
                None => true,
                Some(MadeFrom::Source { base, source, .. }) => has(base) && has(source),
                Some(MadeFrom::Members { slots }) => slots.iter().filter(|s| has(s)).count() >= 2,
            };
            is_kept.push(place != slot as usize && is_whole);
        }
        if slot as usize >= self.slots.len() || !is_kept.contains(&true) {
            return Err(StoreError::BadProfile);
        }
        let mut next = 0;
        let places: Vec<Option<u32>> = is_kept
            .iter()
            .map(|&kept| {
                kept.then(|| {
                    next += 1;
                    next - 1
                })
            })
            .collect();
        let mut kept = is_kept.iter();
        self.slots.retain(|_| kept.next().copied().unwrap_or(false));
        self.renumber_slots(|s| places.get(s as usize).copied().flatten());
        Ok(())
    }

    fn renumber_slots(&mut self, place: impl Fn(u32) -> Option<u32>) {
        let renumber = |slots: &mut Vec<u32>| {
            *slots = slots.iter().filter_map(|&s| place(s)).collect();
        };
        for slot in &mut self.slots {
            match &mut slot.made_from {
                None => {}
                Some(MadeFrom::Members { slots }) => renumber(slots),
                Some(MadeFrom::Source { base, source, .. }) => {
                    *base = place(*base).unwrap_or(*base);
                    *source = place(*source).unwrap_or(*source);
                }
            }
        }
        for panel in self.screens.iter_mut().flat_map(|s| &mut s.panels) {
            if let PanelCharts::Own { slots } = &mut panel.charts {
                renumber(slots);
            }
        }
    }

    /// Adds a panel in the middle of the screen and tells its number.
    pub fn add_panel(&mut self, screen: u32, content: PanelContent) -> Result<u32, StoreError> {
        let charts = if self.uses_open_charts {
            PanelCharts::All
        } else {
            let limit = content.chart_limit();
            let fitting = (0..).zip(&self.slots);
            PanelCharts::Own {
                slots: fitting
                    .filter(|(_, slot)| content.accepts(slot.group))
                    .map(|(place, _)| place)
                    .take(limit)
                    .collect(),
            }
        };
        let screen = self.screen_mut(screen)?;
        let id = screen.panels.iter().map(|p| p.id).max().unwrap_or(0);
        let id = id.checked_add(1).ok_or(StoreError::BadProfile)?;
        let (width, height) = (screen.width / 3.0, screen.height / 3.0);
        screen.panels.push(ProfilePanel {
            id,
            content,
            charts,
            frame: PanelFrame {
                side: PanelSide::Free,
                x: width,
                y: height,
                width,
                height,
            },
            leads_to: None,
        });
        Ok(id)
    }

    /// Panels that showed the charts of the removed one keep showing them.
    pub fn remove_panel(&mut self, screen: u32, panel: u32) -> Result<(), StoreError> {
        let screen = self.screen_mut(screen)?;
        let place = screen.panels.iter().position(|p| p.id == panel);
        let removed = screen.panels.remove(place.ok_or(StoreError::BadProfile)?);
        for other in &mut screen.panels {
            if other.charts == (PanelCharts::Of { panel }) {
                other.charts.clone_from(&removed.charts);
            }
            // The removed one may have looked at this very panel.
            if other.charts == (PanelCharts::Of { panel: other.id }) {
                other.charts = PanelCharts::Own { slots: Vec::new() };
            }
        }
        Ok(())
    }

    /// Moves the panel and stretches it, but not out of the screen. A panel that was at a side
    /// becomes free.
    pub fn place_panel(
        &mut self,
        screen: u32,
        panel: u32,
        frame: PanelFrame,
    ) -> Result<(), StoreError> {
        let screen = self.screen_mut(screen)?;
        let (wide, high) = (screen.width, screen.height);
        let found = screen.panels.iter_mut().find(|p| p.id == panel);
        let found = found.ok_or(StoreError::BadProfile)?;
        let numbers = [frame.x, frame.y, frame.width, frame.height];
        if !numbers.iter().all(|v| v.is_finite()) {
            return Err(StoreError::BadProfile);
        }
        let width = frame.width.clamp(wide * LEAST_PART, wide);
        let height = frame.height.clamp(high * LEAST_PART, high);
        found.frame = PanelFrame {
            side: frame.side,
            x: frame.x.clamp(0.0, wide - width),
            y: frame.y.clamp(0.0, high - height),
            width,
            height,
        };
        Ok(())
    }

    /// Stretches the free panels so that together they take the whole screen.
    pub fn fit_screen(&mut self, screen: u32) -> Result<(), StoreError> {
        let screen = self.screen_mut(screen)?;
        let free = || {
            let panels = screen.panels.iter();
            panels
                .map(|p| p.frame)
                .filter(|f| f.side == PanelSide::Free)
        };
        let least = |v: fn(PanelFrame) -> f64| free().map(v).fold(f64::INFINITY, f64::min);
        let most = |v: fn(PanelFrame) -> f64| free().map(v).fold(f64::NEG_INFINITY, f64::max);
        let (left, top) = (least(|f| f.x), least(|f| f.y));
        let (right, bottom) = (most(|f| f.x + f.width), most(|f| f.y + f.height));
        if !(right > left && bottom > top) {
            // No free panels: those at the sides fit any screen.
            return Ok(());
        }
        let across = screen.width / (right - left);
        let down = screen.height / (bottom - top);
        for panel in &mut screen.panels {
            let f = &mut panel.frame;
            if f.side == PanelSide::Free {
                f.x = (f.x - left) * across;
                f.y = (f.y - top) * down;
                f.width *= across;
                f.height *= down;
            }
        }
        Ok(())
    }

    /// Adds an empty screen after the others, of the size of the last one.
    pub fn add_screen(&mut self, title: String) {
        let size = self.screens.last().map(|s| (s.width, s.height));
        let (width, height) = size.unwrap_or((1350.0, 760.0));
        self.screens.push(ProfileScreen {
            title,
            width,
            height,
            panels: Vec::new(),
        });
    }

    /// The last screen stays.
    pub fn remove_screen(&mut self, screen: u32) -> Result<(), StoreError> {
        if self.screens.len() < 2 || screen as usize >= self.screens.len() {
            return Err(StoreError::BadProfile);
        }
        self.screens.remove(screen as usize);
        self.renumber_screens(|s| match s.cmp(&screen) {
            std::cmp::Ordering::Less => Some(s),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(s - 1),
        });
        Ok(())
    }

    pub fn swap_screens(&mut self, first: u32, second: u32) -> Result<(), StoreError> {
        let count = self.screens.len();
        if first as usize >= count || second as usize >= count {
            return Err(StoreError::BadProfile);
        }
        self.screens.swap(first as usize, second as usize);
        self.renumber_screens(|s| {
            Some(if s == first {
                second
            } else if s == second {
                first
            } else {
                s
            })
        });
        Ok(())
    }

    fn renumber_screens(&mut self, place: impl Fn(u32) -> Option<u32>) {
        for panel in self.screens.iter_mut().flat_map(|s| &mut s.panels) {
            panel.leads_to = panel.leads_to.and_then(&place);
        }
    }

    fn screen_mut(&mut self, screen: u32) -> Result<&mut ProfileScreen, StoreError> {
        self.screens
            .get_mut(screen as usize)
            .ok_or(StoreError::BadProfile)
    }
}

/// One change of a profile, for interfaces that keep the profile as a value.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileEdit {
    AddSlot {
        slot: ProfileSlot,
    },
    RemoveSlot {
        slot: u32,
    },
    AddPanel {
        screen: u32,
        content: PanelContent,
    },
    RemovePanel {
        screen: u32,
        panel: u32,
    },
    PlacePanel {
        screen: u32,
        panel: u32,
        frame: PanelFrame,
    },
    FitScreen {
        screen: u32,
    },
    AddScreen {
        title: String,
    },
    RemoveScreen {
        screen: u32,
    },
    SwapScreens {
        first: u32,
        second: u32,
    },
}

impl ProfileEdit {
    /// The changed profile. The given one stays as it was when the change is impossible.
    pub fn apply(self, profile: &Profile) -> Result<Profile, StoreError> {
        let mut new = profile.clone();
        match self {
            Self::AddSlot { slot } => new.add_slot(slot),
            Self::RemoveSlot { slot } => new.remove_slot(slot)?,
            Self::AddPanel { screen, content } => {
                new.add_panel(screen, content)?;
            }
            Self::RemovePanel { screen, panel } => new.remove_panel(screen, panel)?,
            Self::PlacePanel {
                screen,
                panel,
                frame,
            } => new.place_panel(screen, panel, frame)?,
            Self::FitScreen { screen } => new.fit_screen(screen)?,
            Self::AddScreen { title } => new.add_screen(title),
            Self::RemoveScreen { screen } => new.remove_screen(screen)?,
            Self::SwapScreens { first, second } => new.swap_screens(first, second)?,
        }
        new.check()?;
        Ok(new)
    }
}
