//! Runtime-only launcher ancestry. Birth times prevent PID reuse from attaching
//! an unrelated process to a previous launcher; no inherited rules are saved.
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub born: u64,
    pub path: String,
}
#[derive(Default)]
pub struct Tree {
    records: HashMap<u32, Record>,
}
struct Record {
    process: Process,
    ancestors: Vec<Process>,
}
impl Tree {
    pub fn tracked(&self) -> HashSet<u32> {
        self.records.keys().copied().collect()
    }
    pub fn refresh(&mut self, processes: Vec<Process>, live: &HashSet<u32>) {
        self.records.retain(|pid, _| live.contains(pid));
        let fresh: HashMap<_, _> = processes.into_iter().map(|p| (p.pid, p)).collect();
        let mut next = HashMap::new();
        for process in fresh.values() {
            let mut ancestors = Vec::new();
            let mut seen = HashSet::from([process.pid]);
            let mut child = process;
            for _ in 0..24 {
                if seen.contains(&child.parent) {
                    break;
                }
                if let Some(parent) = fresh.get(&child.parent) {
                    seen.insert(parent.pid);
                    if parent.born >= child.born {
                        break;
                    }
                    ancestors.push(parent.clone());
                    child = parent;
                } else {
                    // A previously verified edge survives the launcher's exit,
                    // but only for this exact lifetime of the still-live child.
                    if let Some(old) = self
                        .records
                        .get(&child.pid)
                        .filter(|old| old.process.born == child.born)
                    {
                        for ancestor in &old.ancestors {
                            if !seen.insert(ancestor.pid) {
                                break;
                            }
                            ancestors.push(ancestor.clone());
                        }
                    }
                    break;
                }
            }
            next.insert(
                process.pid,
                Record {
                    process: process.clone(),
                    ancestors,
                },
            );
        }
        self.records = next;
    }
    pub fn ancestors(&self, pid: u32, born: u64) -> Vec<Process> {
        self.records
            .get(&pid)
            .filter(|r| r.process.born == born)
            .map(|r| r.ancestors.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(pid: u32, parent: u32, born: u64, path: &str) -> Process {
        Process {
            pid,
            parent,
            born,
            path: path.into(),
        }
    }
    #[test]
    fn launcher_game_chain_survives_launcher_exit_but_not_pid_reuse() {
        let launcher = p(10, 1, 100, "launcher.exe");
        let bridge = p(20, 10, 200, "runner.exe");
        let game = p(30, 20, 300, "game.exe");
        let mut tree = Tree::default();
        tree.refresh(
            vec![launcher, bridge, game.clone()],
            &HashSet::from([10, 20, 30]),
        );
        assert_eq!(
            tree.ancestors(30, 300)
                .iter()
                .map(|p| p.path.as_str())
                .collect::<Vec<_>>(),
            vec!["runner.exe", "launcher.exe"]
        );
        tree.refresh(vec![game], &HashSet::from([30]));
        assert_eq!(tree.ancestors(30, 300).len(), 2);
        tree.refresh(vec![p(30, 20, 900, "other.exe")], &HashSet::from([30]));
        assert!(tree.ancestors(30, 900).is_empty());
    }
    #[test]
    fn a_reused_parent_pid_cannot_attach_a_newer_unrelated_parent() {
        let mut tree = Tree::default();
        tree.refresh(
            vec![p(10, 1, 500, "unrelated.exe"), p(30, 10, 300, "game.exe")],
            &HashSet::from([10, 30]),
        );
        assert!(tree.ancestors(30, 300).is_empty());
        tree.refresh(vec![], &HashSet::new());
        assert!(tree.tracked().is_empty());
    }
}
