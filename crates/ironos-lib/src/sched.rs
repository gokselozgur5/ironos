//! Task state representations for round-robin scheduler.

/// Maximum length of a task name in bytes.
pub const MAX_TASK_NAME_LEN: usize = 16;

/// State of a managed task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    /// Task is ready to be scheduled.
    Ready,
    /// Task is currently executing.
    Running,
    /// Task is blocked waiting for an event.
    Blocked,
    /// Task has completed execution.
    Exited,
}

/// A single task control entry in the scheduler table.
#[derive(Clone, Copy)]
pub struct TaskEntry {
    /// Unique task identifier.
    pub id: usize,
    name: [u8; MAX_TASK_NAME_LEN],
    name_len: usize,
    /// Current task execution state.
    pub state: TaskState,
    /// Accumulated runtime ticks.
    pub ticks: u64,
    used: bool,
}

impl TaskEntry {
    /// Creates an empty task slot.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            id: 0,
            name: [0u8; MAX_TASK_NAME_LEN],
            name_len: 0,
            state: TaskState::Exited,
            ticks: 0,
            used: false,
        }
    }

    /// Returns the task name as a string slice.
    #[must_use]
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("")
    }

    /// Returns whether this entry slot is in use.
    #[must_use]
    pub const fn is_used(&self) -> bool {
        self.used
    }
}

/// Fixed-slot round-robin cooperative/preemptive scheduler table.
pub struct Scheduler<const N: usize> {
    tasks: [TaskEntry; N],
    current: Option<usize>,
    next_id: usize,
}

impl<const N: usize> Scheduler<N> {
    /// Creates an empty scheduler table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tasks: [TaskEntry::empty(); N],
            current: None,
            next_id: 1,
        }
    }

    /// Spawns a new task in the first available slot.
    pub fn spawn(&mut self, name: &str) -> Result<usize, &'static str> {
        let name_bytes = name.as_bytes();
        if name_bytes.is_empty() || name_bytes.len() > MAX_TASK_NAME_LEN {
            return Err("invalid task name length");
        }
        for slot in &mut self.tasks {
            if !slot.used {
                slot.id = self.next_id;
                self.next_id += 1;
                slot.name[..name_bytes.len()].copy_from_slice(name_bytes);
                slot.name_len = name_bytes.len();
                slot.state = TaskState::Ready;
                slot.ticks = 0;
                slot.used = true;
                return Ok(slot.id);
            }
        }
        Err("scheduler table full")
    }

    /// Schedules the next ready task using round-robin policy.
    pub fn schedule_next(&mut self) -> Option<usize> {
        let start = match self.current {
            Some(idx) => (idx + 1) % N,
            None => 0,
        };

        for offset in 0..N {
            let idx = (start + offset) % N;
            if self.tasks[idx].used && self.tasks[idx].state == TaskState::Ready {
                if let Some(prev) = self.current {
                    if self.tasks[prev].used && self.tasks[prev].state == TaskState::Running {
                        self.tasks[prev].state = TaskState::Ready;
                    }
                }
                self.tasks[idx].state = TaskState::Running;
                self.current = Some(idx);
                return Some(self.tasks[idx].id);
            }
        }
        if let Some(prev) = self.current {
            if self.tasks[prev].used && self.tasks[prev].state == TaskState::Running {
                return Some(self.tasks[prev].id);
            }
        }
        None
    }

    /// Increments accumulated tick count for the currently running task.
    pub fn on_tick(&mut self) {
        if let Some(idx) = self.current {
            if self.tasks[idx].used && self.tasks[idx].state == TaskState::Running {
                self.tasks[idx].ticks = self.tasks[idx].ticks.saturating_add(1);
            }
        }
    }

    /// Terminates and frees the task slot matching `task_id`.
    pub fn terminate(&mut self, task_id: usize) -> bool {
        for (idx, task) in self.tasks.iter_mut().enumerate() {
            if task.used && task.id == task_id {
                task.used = false;
                task.state = TaskState::Ready;
                if self.current == Some(idx) {
                    self.current = None;
                }
                return true;
            }
        }
        false
    }

    /// Returns the sum of ticks accumulated across all active tasks.
    #[must_use]
    pub fn total_ticks(&self) -> u64 {
        self.tasks
            .iter()
            .filter(|t| t.used)
            .map(|t| t.ticks)
            .sum()
    }

    /// Returns an iterator over all active tasks.
    pub fn tasks(&self) -> impl Iterator<Item = &TaskEntry> {
        self.tasks.iter().filter(|t| t.used)
    }

    /// Returns the number of active tasks in the scheduler.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.used).count()
    }

    /// Returns true if no tasks are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.active_count() == 0
    }

    /// Returns the ID of the currently running task, if any.
    #[must_use]
    pub fn current_task_id(&self) -> Option<usize> {
        let idx = self.current?;
        if self.tasks[idx].used && self.tasks[idx].state == TaskState::Running {
            Some(self.tasks[idx].id)
        } else {
            None
        }
    }
}

impl<const N: usize> Default for Scheduler<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scheduler_spawn_and_round_robin() {
        let mut sched = Scheduler::<4>::new();
        let id1 = sched.spawn("idle").unwrap();
        let id2 = sched.spawn("shell").unwrap();
        assert_eq!(id1, 1);
        assert_eq!(id2, 2);

        assert_eq!(sched.schedule_next(), Some(id1));
        sched.on_tick();
        sched.on_tick();

        assert_eq!(sched.schedule_next(), Some(id2));
        sched.on_tick();

        assert_eq!(sched.schedule_next(), Some(id1));

        let tasks: [TaskEntry; 4] = sched.tasks;
        assert_eq!(tasks[0].ticks, 2);
        assert_eq!(tasks[1].ticks, 1);
    }

    #[test]
    fn test_single_task_round_robin_keeps_running() {
        let mut sched = Scheduler::<4>::new();
        let id = sched.spawn("single").unwrap();
        assert_eq!(sched.schedule_next(), Some(id));
        sched.on_tick();
        assert_eq!(sched.schedule_next(), Some(id));
        sched.on_tick();
        assert_eq!(sched.schedule_next(), Some(id));
    }

    #[test]
    fn test_scheduler_limits() {
        let mut sched = Scheduler::<2>::new();
        assert!(sched.spawn("t1").is_ok());
        assert!(sched.spawn("t2").is_ok());
        assert!(sched.spawn("t3").is_err());
        assert!(sched.spawn("a_very_long_name_exceeding_limit").is_err());
    }

    #[test]
    fn test_empty_scheduler_default_and_current_task_id() {
        let mut sched = Scheduler::<2>::default();
        assert_eq!(sched.active_count(), 0);
        assert_eq!(sched.current_task_id(), None);
        assert_eq!(sched.schedule_next(), None);
        sched.on_tick();
        assert_eq!(sched.current_task_id(), None);
    }

    #[test]
    fn test_active_count_and_multi_task_wraparound() {
        let mut sched = Scheduler::<3>::new();
        let a = sched.spawn("a").unwrap();
        let b = sched.spawn("b").unwrap();
        let c = sched.spawn("c").unwrap();
        assert_eq!(sched.active_count(), 3);

        assert_eq!(sched.schedule_next(), Some(a));
        assert_eq!(sched.current_task_id(), Some(a));
        assert_eq!(sched.schedule_next(), Some(b));
        assert_eq!(sched.schedule_next(), Some(c));
        assert_eq!(sched.schedule_next(), Some(a));
        assert_eq!(sched.current_task_id(), Some(a));
    }

    #[test]
    fn test_is_empty_and_tasks_iterator() {
        let mut sched = Scheduler::<2>::new();
        assert!(sched.is_empty());
        assert_eq!(sched.tasks().count(), 0);
        let id = sched.spawn("worker").unwrap();
        assert!(!sched.is_empty());
        assert_eq!(sched.tasks().count(), 1);
        assert_eq!(sched.tasks().next().unwrap().id, id);
    }

    #[test]
    fn test_zero_capacity_scheduler() {
        let mut sched = Scheduler::<0>::new();
        assert!(sched.is_empty());
        assert_eq!(sched.active_count(), 0);
        assert!(sched.spawn("none").is_err());
        assert_eq!(sched.schedule_next(), None);
        assert_eq!(sched.current_task_id(), None);
    }

    #[test]
    fn test_multi_round_fairness() {
        let mut sched = Scheduler::<2>::new();
        let t1 = sched.spawn("t1").unwrap();
        let t2 = sched.spawn("t2").unwrap();
        for _ in 0..3 {
            assert_eq!(sched.schedule_next(), Some(t1));
            sched.on_tick();
            assert_eq!(sched.schedule_next(), Some(t2));
            sched.on_tick();
        }
        assert!(sched.tasks().all(|t| t.ticks == 3));
    }

    #[test]
    fn test_tasks_iterator_yields_all_spawned() {
        let mut sched = Scheduler::<2>::new();
        let t1 = sched.spawn("alpha").unwrap();
        let t2 = sched.spawn("beta").unwrap();
        assert_eq!(sched.tasks().count(), 2);
        assert_eq!(sched.active_count(), 2);
        assert_ne!(t1, t2);
    }

    #[test]
    fn test_spawn_fails_when_capacity_reached() {
        let mut sched = Scheduler::<1>::new();
        assert!(sched.spawn("only").is_ok());
        assert!(sched.spawn("extra").is_err());
        assert_eq!(sched.active_count(), 1);
    }

    #[test]
    fn test_current_task_id_tracks_scheduled_task() {
        let mut sched = Scheduler::<2>::new();
        let t1 = sched.spawn("t1").unwrap();
        assert_eq!(sched.current_task_id(), None);
        assert_eq!(sched.schedule_next(), Some(t1));
        assert_eq!(sched.current_task_id(), Some(t1));
    }

    #[test]
    fn test_on_tick_is_safe_when_idle() {
        let mut sched = Scheduler::<2>::new();
        sched.on_tick();
        assert_eq!(sched.current_task_id(), None);
        assert!(sched.is_empty());
    }

    #[test]
    fn test_terminate_removes_task_and_clears_current() {
        let mut sched = Scheduler::<2>::new();
        let t1 = sched.spawn("t1").unwrap();
        assert_eq!(sched.schedule_next(), Some(t1));
        assert!(sched.terminate(t1));
        assert_eq!(sched.current_task_id(), None);
        assert!(sched.is_empty());
        assert!(!sched.terminate(t1));
    }

    #[test]
    fn test_total_ticks_sums_ticks_across_tasks() {
        let mut sched = Scheduler::<2>::new();
        sched.spawn("a").unwrap();
        sched.spawn("b").unwrap();
        sched.schedule_next();
        sched.on_tick();
        sched.on_tick();
        sched.schedule_next();
        sched.on_tick();
        assert_eq!(sched.total_ticks(), 3);
    }
}
