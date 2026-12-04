use crate::config::AppId;
use crate::sys::optimizer::{set_process_eco_qos, trim_single_process};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DietAction {
    EnableEcoQoS(u32),
    DisableEcoQoS(u32),
    TrimWorkingSet(u32),
}

#[derive(Debug)]
pub struct RamDietTracker {
    pub idle_threshold_secs: u64,
    last_focused_at: HashMap<AppId, u64>,
    throttled_pids: HashSet<u32>,
    throttled_apps: HashSet<AppId>,
}

impl RamDietTracker {
    pub fn new(idle_threshold_secs: u64) -> Self {
        Self {
            idle_threshold_secs,
            last_focused_at: HashMap::new(),
            throttled_pids: HashSet::new(),
            throttled_apps: HashSet::new(),
        }
    }

    pub fn is_throttled(&self, pid: u32) -> bool {
        self.throttled_pids.contains(&pid)
    }

    pub fn is_app_throttled(&self, id: AppId) -> bool {
        self.throttled_apps.contains(&id)
    }

    fn is_diet_eligible(id: AppId) -> bool {
        matches!(id, AppId::Chrome | AppId::Gemini)
    }

    pub fn evaluate(
        &mut self,
        now_secs: u64,
        focused: Option<AppId>,
        running_pids: &[(AppId, u32)],
    ) -> Vec<DietAction> {
        let mut actions = Vec::new();
        let active_pid_set: HashSet<u32> = running_pids.iter().map(|(_, p)| *p).collect();
        self.throttled_pids.retain(|p| active_pid_set.contains(p));

        if let Some(foc) = focused {
            self.last_focused_at.insert(foc, now_secs);
            self.throttled_apps.remove(&foc);
        }

        for &(app_id, pid) in running_pids {
            if !Self::is_diet_eligible(app_id) {
                continue;
            }

            if focused == Some(app_id) {
                if self.throttled_pids.remove(&pid) {
                    actions.push(DietAction::DisableEcoQoS(pid));
                }
                continue;
            }

            let last_seen = *self.last_focused_at.entry(app_id).or_insert(now_secs);
            if now_secs.saturating_sub(last_seen) >= self.idle_threshold_secs
                && self.throttled_pids.insert(pid)
            {
                self.throttled_apps.insert(app_id);
                actions.push(DietAction::EnableEcoQoS(pid));
                actions.push(DietAction::TrimWorkingSet(pid));
            }
        }

        actions
    }
}

pub fn apply_diet_actions(actions: &[DietAction]) {
    for &action in actions {
        match action {
            DietAction::EnableEcoQoS(pid) => {
                let _ = set_process_eco_qos(pid, true);
            }
            DietAction::DisableEcoQoS(pid) => {
                let _ = set_process_eco_qos(pid, false);
            }
            DietAction::TrimWorkingSet(pid) => {
                let _ = trim_single_process(pid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ram_diet_throttles_chrome_and_gemini_after_60s_never_antigravity_or_happ() {
        let mut diet = RamDietTracker::new(60);
        let pids = [
            (AppId::Antigravity, 100),
            (AppId::Gemini, 200),
            (AppId::Chrome, 300),
            (AppId::Happ, 400),
        ];

        // At t=0, Antigravity is focused; Chrome & Gemini start background timer
        let a0 = diet.evaluate(0, Some(AppId::Antigravity), &pids);
        assert!(a0.is_empty());

        // At t=59s still below threshold
        let a59 = diet.evaluate(59, Some(AppId::Antigravity), &pids);
        assert!(a59.is_empty());

        // At t=61s Chrome and Gemini enter EcoQoS + trim, Antigravity & Happ untouched
        let a61 = diet.evaluate(61, Some(AppId::Antigravity), &pids);
        assert!(a61.contains(&DietAction::EnableEcoQoS(200)));
        assert!(a61.contains(&DietAction::TrimWorkingSet(200)));
        assert!(a61.contains(&DietAction::EnableEcoQoS(300)));
        assert!(a61.contains(&DietAction::TrimWorkingSet(300)));
        assert!(!a61.contains(&DietAction::EnableEcoQoS(100)));
        assert!(!a61.contains(&DietAction::EnableEcoQoS(400)));

        // At t=70s already throttled -> no spam
        let a70 = diet.evaluate(70, Some(AppId::Antigravity), &pids);
        assert!(a70.is_empty());

        // User switches to Chrome at t=80s -> Chrome immediately exits EcoQoS
        let a80 = diet.evaluate(80, Some(AppId::Chrome), &pids);
        assert_eq!(a80, vec![DietAction::DisableEcoQoS(300)]);

        // Even after 500s with Chrome focused, Antigravity (100) and Happ (400) are NEVER throttled!
        let a500 = diet.evaluate(500, Some(AppId::Chrome), &pids);
        assert!(!a500.contains(&DietAction::EnableEcoQoS(100)));
        assert!(!a500.contains(&DietAction::EnableEcoQoS(400)));
    }
}
