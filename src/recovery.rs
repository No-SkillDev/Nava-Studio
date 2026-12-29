//! Source health for native game capture. Only a confirmed moving copy can replace it.

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Wait,
    Check,
    Cancel,
    Switch,
}

#[derive(Default)]
pub struct Gate {
    sample: u16,
    revision: u16,
    unchanged: u16,
    checking: Option<u64>,
    cooldown: u64,
}

impl Gate {
    pub fn reset_check(&mut self, now: u64) {
        self.checking = None;
        self.cooldown = now + 8000;
        self.unchanged = 0;
    }
    pub fn step(&mut self, main: u32, alternate: u32, now: u64) -> Action {
        let sample = (main >> 16) as u16;
        let delta = sample.wrapping_sub(self.sample);
        let moved = main as u16 != self.revision;
        self.sample = sample;
        self.revision = main as u16;
        self.unchanged = if moved {
            0
        } else {
            self.unchanged.saturating_add(delta)
        };
        if let Some(start) = self.checking {
            if moved || now.saturating_sub(start) > 5000 {
                self.reset_check(now);
                return Action::Cancel;
            }
            if delta > 0 && alternate as u16 >= 2 && alternate >> 16 >= 3 {
                return Action::Switch;
            }
        } else if delta > 0 && self.unchanged >= 6 && now >= self.cooldown {
            self.checking = Some(now);
            return Action::Check;
        }
        Action::Wait
    }
}

pub fn fits([x, y, r, b]: [i32; 4], monitor: [i32; 4]) -> bool {
    x < r && y < b && x >= monitor[0] && y >= monitor[1] && r <= monitor[2] && b <= monitor[3]
}
pub fn names(id: &str) -> Option<(String, String)> {
    let decode = |s: &str| s.replace("#3A", ":").replace("#22", "#");
    let mut parts = id.split(':');
    let (title, class) = (parts.next()?, parts.next()?);
    if title.is_empty() || class.is_empty() || parts.next()?.is_empty() || parts.next().is_some() {
        return None;
    }
    Some((decode(title), decode(class)))
}

// OBS encodes window IDs as title:class:exe, escaping literal colons.
pub fn unique(id: &str, list: &[&str]) -> bool {
    let Some((title, _)) = id.split_once(':') else {
        return false;
    };
    if id.split(':').count() != 3 || id.split(':').any(str::is_empty) {
        return false;
    }
    let mut same = list.iter().copied().filter(|w| {
        w.split_once(':')
            .is_some_and(|(t, _)| t.eq_ignore_ascii_case(title))
    });
    same.next() == Some(id) && same.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(n: u16, changes: u16) -> u32 {
        ((n as u32) << 16) | u32::from(changes)
    }
    #[test]
    fn rejects_partial_or_minimized_game_window() {
        let monitor = [0, 0, 1920, 1080];
        assert!(fits(monitor, monitor));
        assert!(fits([-1800, 10, -10, 1040], [-1920, 0, 0, 1080]));
        assert!(!fits([1200, 760, 3120, 1840], monitor));
        assert!(!fits([15, 20, 15, 20], monitor));
    }
    #[test]
    fn escaped_window_names_are_preserved() {
        assert_eq!(
            names("Race#3A Q#221:Class:Rally.exe"),
            Some(("Race: Q#1".into(), "Class".into()))
        );
        assert_eq!(names("Race::Rally.exe"), None);
    }
    #[test]
    fn delayed_window_warmup_and_infrequent_ui_poll() {
        let mut g = Gate::default();
        assert_eq!(g.step(sample(9, 0), 0, 3000), Action::Check);
        assert_eq!(g.step(sample(13, 0), 0, 4000), Action::Wait);
        assert_eq!(g.step(sample(16, 0), sample(2, 0), 5000), Action::Wait);
        assert_eq!(g.step(sample(20, 0), sample(6, 3), 6000), Action::Switch);
    }
    #[test]
    fn held_game_needs_independent_motion() {
        let mut g = Gate::default();
        for i in 1..6 {
            assert_eq!(g.step(sample(i, 0), 0, i as u64 * 250), Action::Wait);
        }
        assert_eq!(g.step(sample(8, 0), 0, 2000), Action::Check);
        assert_eq!(g.step(sample(9, 0), sample(1, 0), 2250), Action::Wait);
        assert_eq!(g.step(sample(10, 0), sample(2, 1), 2500), Action::Wait);
        assert_eq!(g.step(sample(11, 0), sample(3, 2), 2750), Action::Switch);
    }
    #[test]
    fn idle_menus_and_masked_callbacks_do_not_switch() {
        let mut g = Gate::default();
        assert_eq!(g.step(0, 0, 4000), Action::Wait);
        assert_eq!(g.step(sample(8, 0), 0, 4300), Action::Check);
        assert_eq!(g.step(sample(8, 0), sample(4, 3), 4550), Action::Wait);
        assert_eq!(g.step(sample(28, 0), sample(5, 0), 9800), Action::Cancel);
        assert_eq!(g.step(sample(34, 0), 0, 10200), Action::Wait);
    }
    #[test]
    fn recovered_primary_has_priority_even_after_counter_wrap() {
        let mut g = Gate::default();
        g.step(sample(65527, 65535), 0, 500);
        assert_eq!(g.step(sample(65535, 65535), 0, 2500), Action::Check);
        assert_eq!(g.step(sample(1, 0), sample(3, 2), 3000), Action::Cancel);
    }
    #[test]
    fn rejects_ambiguous_window_or_changed_executable() {
        let id = "Game:Win:game.exe";
        assert!(unique(id, &[id]));
        assert!(!unique(id, &[id, id]));
        assert!(!unique(id, &[id, "Game:Other:browser.exe"]));
        assert!(!unique(id, &["Game:Win:other.exe"]));
        assert!(!unique("", &[""]));
    }
}
