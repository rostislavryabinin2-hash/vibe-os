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
        let active: Vec<AppId> = focused.into_iter().collect();
        self.evaluate_multi(now_secs, &active, running_pids)
    }

    pub fn evaluate_multi(
        &mut self,
        now_secs: u64,
        active_apps: &[AppId],
        running_pids: &[(AppId, u32)],
    ) -> Vec<DietAction> {
        let mut actions = Vec::new();
        let active_pid_set: HashSet<u32> = running_pids.iter().map(|(_, p)| *p).collect();
        self.throttled_pids.retain(|p| active_pid_set.contains(p));

        for &act in active_apps {
            self.last_focused_at.insert(act, now_secs);
            self.throttled_apps.remove(&act);
        }

        for &(app_id, pid) in running_pids {
            if !Self::is_diet_eligible(app_id) {
                continue;
            }

            if active_apps.contains(&app_id) {
                if self.throttled_pids.remove(&pid) {
                    actions.push(DietAction::DisableEcoQoS(pid));
                }
                continue;
            }

            let last_seen = *self.last_focused_at.entry(app_id).or_insert(now_secs);
            if now_secs.saturating_sub(last_seen) >= self.idle_threshold_secs
                && self.throttled_pids.insert(pid)
            {
                actions.push(DietAction::EnableEcoQoS(pid));
                actions.push(DietAction::TrimWorkingSet(pid));
            }
        }

        // Recompute throttled_apps from currently throttled live PIDs so exited apps clear cleanly
        self.throttled_apps.clear();
        for &(app_id, pid) in running_pids {
            if self.throttled_pids.contains(&pid) {
                self.throttled_apps.insert(app_id);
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

        let a0 = diet.evaluate(0, Some(AppId::Antigravity), &pids);
        assert!(a0.is_empty());

        let a59 = diet.evaluate(59, Some(AppId::Antigravity), &pids);
        assert!(a59.is_empty());

        let a61 = diet.evaluate(61, Some(AppId::Antigravity), &pids);
        assert!(a61.contains(&DietAction::EnableEcoQoS(200)));
        assert!(a61.contains(&DietAction::TrimWorkingSet(200)));
        assert!(a61.contains(&DietAction::EnableEcoQoS(300)));
        assert!(a61.contains(&DietAction::TrimWorkingSet(300)));
        assert!(!a61.contains(&DietAction::EnableEcoQoS(100)));
        assert!(!a61.contains(&DietAction::EnableEcoQoS(400)));

        let a70 = diet.evaluate(70, Some(AppId::Antigravity), &pids);
        assert!(a70.is_empty());

        let a80 = diet.evaluate(80, Some(AppId::Chrome), &pids);
        assert_eq!(a80, vec![DietAction::DisableEcoQoS(300)]);

        let a500 = diet.evaluate(500, Some(AppId::Chrome), &pids);
        assert!(!a500.contains(&DietAction::EnableEcoQoS(100)));
        assert!(!a500.contains(&DietAction::EnableEcoQoS(400)));
    }

    #[test]
    fn test_ram_diet_respects_multiple_active_split_apps_and_clears_closed_apps() {
        let mut diet = RamDietTracker::new(60);
        let pids = [(AppId::Antigravity, 100), (AppId::Chrome, 300)];

        let _ = diet.evaluate_multi(0, &[AppId::Antigravity, AppId::Chrome], &pids);
        let acts = diet.evaluate_multi(120, &[AppId::Antigravity, AppId::Chrome], &pids);
        assert!(acts.is_empty(), "visible split app must never be throttled");

        let _ = diet.evaluate_multi(200, &[AppId::Antigravity], &pids);
        assert!(diet.is_app_throttled(AppId::Chrome));

        let _ = diet.evaluate_multi(210, &[AppId::Antigravity], &[(AppId::Antigravity, 100)]);
        assert!(!diet.is_app_throttled(AppId::Chrome));
    }
}
