//! Turns process snapshots into program-level start and exit events.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use serde::{Deserialize, Serialize};

/// Normalised identifier of a program (lower-case executable name or bundle id).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct ProgramId(String);

impl From<String> for ProgramId {
    fn from(raw: String) -> Self {
        Self::new(&raw)
    }
}

impl From<ProgramId> for String {
    fn from(program: ProgramId) -> Self {
        program.0
    }
}

impl ProgramId {
    /// Normalises `raw` (trimmed, lower case) so that matching ignores case.
    pub fn new(raw: &str) -> Self {
        Self(raw.trim().to_lowercase())
    }

    /// The normalised identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProgramId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// One running process as reported by the operating system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub program: ProgramId,
}

impl ProcessInfo {
    /// Convenience constructor.
    pub fn new(pid: u32, parent_pid: Option<u32>, program: &str) -> Self {
        Self { pid, parent_pid, program: ProgramId::new(program) }
    }
}

/// A program changed between "not running" and "running".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramTransition {
    /// The first process of the program appeared.
    Started(ProgramId),
    /// The last process of the program disappeared.
    Exited(ProgramId),
}

/// Remembers which programs run and reports transitions between snapshots.
///
/// The first snapshot is the baseline: programs already running do not count as started.
#[derive(Debug, Default)]
pub struct ProgramTracker {
    running: Option<RunningPrograms>,
    latest: Vec<ProcessInfo>,
    /// Number of snapshots seen so far.
    generation: u64,
    /// When each process was first seen running its current program.
    first_seen: HashMap<u32, (ProgramId, u64)>,
}

impl ProgramTracker {
    /// Creates a tracker that has not seen a snapshot yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds a full process list and returns the transitions since the previous one,
    /// ordered by program id (starts before exits).
    pub fn update(&mut self, snapshot: Vec<ProcessInfo>) -> Vec<ProgramTransition> {
        self.generation += 1;
        let mut current = RunningPrograms::new();
        let mut first_seen = HashMap::with_capacity(snapshot.len());
        for process in &snapshot {
            current.entry(process.program.clone()).or_default().insert(process.pid);
            let since = match self.first_seen.get(&process.pid) {
                Some((program, since)) if *program == process.program => *since,
                _ => self.generation,
            };
            first_seen.insert(process.pid, (process.program.clone(), since));
        }
        self.first_seen = first_seen;
        self.latest = snapshot;
        let transitions =
            self.running.as_ref().map(|previous| diff(previous, &current)).unwrap_or_default();
        self.running = Some(current);
        transitions
    }

    /// Process ids of `program` and all their descendants in the latest snapshot, sorted.
    ///
    /// A parent id only counts when that process was seen no later than its child: the
    /// system reuses the ids of ended processes, so an older child can point at an id that
    /// now belongs to an unrelated, newer process.
    pub fn process_tree(&self, program: &ProgramId) -> Vec<u32> {
        let since = |pid: u32| self.first_seen.get(&pid).map(|(_, since)| *since);
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for process in &self.latest {
            if let Some(parent) = process.parent_pid
                && since(parent) <= since(process.pid)
            {
                children.entry(parent).or_default().push(process.pid);
            }
        }
        let mut found = BTreeSet::new();
        let mut pending: Vec<u32> = self
            .latest
            .iter()
            .filter(|process| &process.program == program)
            .map(|process| process.pid)
            .collect();
        while let Some(pid) = pending.pop() {
            if found.insert(pid) {
                pending.extend(children.get(&pid).into_iter().flatten().copied());
            }
        }
        found.into_iter().collect()
    }
}

type RunningPrograms = BTreeMap<ProgramId, BTreeSet<u32>>;

fn diff(previous: &RunningPrograms, current: &RunningPrograms) -> Vec<ProgramTransition> {
    let started = current
        .keys()
        .filter(|program| !previous.contains_key(*program))
        .cloned()
        .map(ProgramTransition::Started);
    let exited = previous
        .keys()
        .filter(|program| !current.contains_key(*program))
        .cloned()
        .map(ProgramTransition::Exited);
    started.chain(exited).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(program: &str) -> ProgramTransition {
        ProgramTransition::Started(ProgramId::new(program))
    }

    fn exited(program: &str) -> ProgramTransition {
        ProgramTransition::Exited(ProgramId::new(program))
    }

    #[test]
    fn program_ids_ignore_case_and_whitespace() {
        assert_eq!(ProgramId::new("  MS-Teams.EXE "), ProgramId::new("ms-teams.exe"));
        assert_eq!(ProgramId::new("Word").as_str(), "word");
        assert_eq!(ProgramId::new("Word").to_string(), "word");
    }

    #[test]
    fn first_snapshot_is_only_a_baseline() {
        let mut tracker = ProgramTracker::new();
        assert!(tracker.update(vec![ProcessInfo::new(1, None, "word.exe")]).is_empty());
    }

    #[test]
    fn reports_start_of_first_instance_only() {
        let mut tracker = ProgramTracker::new();
        tracker.update(vec![ProcessInfo::new(1, None, "explorer.exe")]);
        let snapshot = vec![
            ProcessInfo::new(1, None, "explorer.exe"),
            ProcessInfo::new(5, Some(1), "ms-teams.exe"),
            ProcessInfo::new(6, Some(5), "ms-teams.exe"),
        ];
        assert_eq!(tracker.update(snapshot.clone()), vec![started("ms-teams.exe")]);
        let mut more = snapshot;
        more.push(ProcessInfo::new(7, Some(5), "ms-teams.exe"));
        assert!(tracker.update(more).is_empty());
    }

    #[test]
    fn reports_exit_when_last_instance_disappears() {
        let mut tracker = ProgramTracker::new();
        tracker
            .update(vec![ProcessInfo::new(5, None, "a.exe"), ProcessInfo::new(6, None, "a.exe")]);
        assert!(tracker.update(vec![ProcessInfo::new(6, None, "a.exe")]).is_empty());
        assert_eq!(tracker.update(Vec::new()), vec![exited("a.exe")]);
    }

    #[test]
    fn orders_starts_before_exits_by_program() {
        let mut tracker = ProgramTracker::new();
        tracker.update(vec![ProcessInfo::new(1, None, "old.exe")]);
        let transitions = tracker.update(vec![
            ProcessInfo::new(3, None, "zeta.exe"),
            ProcessInfo::new(2, None, "alpha.exe"),
        ]);
        assert_eq!(transitions, vec![started("alpha.exe"), started("zeta.exe"), exited("old.exe")]);
    }

    #[test]
    fn process_tree_contains_instances_and_descendants() {
        let mut tracker = ProgramTracker::new();
        tracker.update(vec![
            ProcessInfo::new(1, None, "explorer.exe"),
            ProcessInfo::new(10, Some(1), "ms-teams.exe"),
            ProcessInfo::new(11, Some(10), "msedgewebview2.exe"),
            ProcessInfo::new(12, Some(11), "msedgewebview2.exe"),
            ProcessInfo::new(20, Some(1), "ms-teams.exe"),
            ProcessInfo::new(30, Some(1), "word.exe"),
        ]);
        assert_eq!(tracker.process_tree(&ProgramId::new("MS-TEAMS.exe")), vec![10, 11, 12, 20]);
        assert!(tracker.process_tree(&ProgramId::new("missing.exe")).is_empty());
    }

    #[test]
    fn process_tree_survives_parent_cycles() {
        let mut tracker = ProgramTracker::new();
        tracker.update(vec![ProcessInfo::new(1, Some(2), "a"), ProcessInfo::new(2, Some(1), "b")]);
        assert_eq!(tracker.process_tree(&ProgramId::new("a")), vec![1, 2]);
    }

    #[test]
    fn process_tree_ignores_parents_that_reused_an_older_id() {
        let mut tracker = ProgramTracker::new();
        // Explorer's parent (7) has ended; later Teams gets id 7 and starts a child.
        tracker.update(vec![ProcessInfo::new(1, Some(7), "explorer.exe")]);
        tracker.update(vec![
            ProcessInfo::new(1, Some(7), "explorer.exe"),
            ProcessInfo::new(7, None, "teams.exe"),
            ProcessInfo::new(8, Some(7), "teams-helper.exe"),
        ]);
        assert_eq!(tracker.process_tree(&ProgramId::new("teams.exe")), vec![7, 8]);
    }

    #[test]
    fn a_process_that_switches_program_counts_as_new() {
        let mut tracker = ProgramTracker::new();
        tracker
            .update(vec![ProcessInfo::new(5, None, "launcher"), ProcessInfo::new(6, Some(5), "x")]);
        // Process 5 replaced itself with another program (exec); 6 is older than that.
        let transitions = tracker
            .update(vec![ProcessInfo::new(5, None, "firefox"), ProcessInfo::new(6, Some(5), "x")]);
        assert_eq!(transitions, vec![started("firefox"), exited("launcher")]);
        assert_eq!(tracker.process_tree(&ProgramId::new("firefox")), vec![5]);
    }

    #[test]
    fn program_ids_serialize_as_normalised_strings() {
        let program: ProgramId = serde_json::from_str("\" Teams.EXE \"").unwrap();
        assert_eq!(program, ProgramId::new("teams.exe"));
        assert_eq!(serde_json::to_string(&program).unwrap(), "\"teams.exe\"");
    }
}
