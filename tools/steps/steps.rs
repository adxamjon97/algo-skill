//! Where the time of a whole path goes: one table "step, time, share". Copy the file into the project as a module.
//!
//! ```ignore
//! let mut steps = Steps::start();
//! let rows = steps.measure("read the base", || read_rows());
//! let page = steps.measure("draw", || draw(&rows));
//! println!("{}", steps.table());
//! ```
//!
//! Steps do not nest: to look inside one, give it its own `Steps`. The last line, "not covered", is the time that no
//! step has; if it is large, a step is missing.

use std::fmt::Write;
use std::time::{Duration, Instant};

pub struct Steps {
    started: Instant,
    spent: Vec<(&'static str, u32, Duration)>,
}

impl Steps {
    pub fn start() -> Self {
        Self { started: Instant::now(), spent: Vec::new() }
    }

    /// Runs `work` and adds its time to the step `name`; the same name again adds to the same line.
    pub fn measure<Output>(&mut self, name: &'static str, work: impl FnOnce() -> Output) -> Output {
        let begin = Instant::now();
        let output = work();
        self.add(name, begin.elapsed());
        output
    }

    /// Adds a time measured elsewhere, for example around an `.await`.
    pub fn add(&mut self, name: &'static str, time: Duration) {
        match self.spent.iter_mut().find(|(known, _, _)| *known == name) {
            Some((_, calls, total)) => {
                *calls += 1;
                *total += time;
            }
            None => self.spent.push((name, 1, time)),
        }
    }

    pub fn table(&self) -> String {
        self.table_of(self.started.elapsed())
    }

    fn table_of(&self, whole: Duration) -> String {
        let covered: Duration = self.spent.iter().map(|(_, _, time)| *time).sum();
        let rest = ("not covered", 1, whole.saturating_sub(covered));
        let mut text = format!("{:<40} {:>6} {:>10} {:>6}\n", "step", "calls", "ms", "share");
        for (name, calls, time) in self.spent.iter().copied().chain([rest]) {
            let share = time.as_secs_f64() / whole.as_secs_f64().max(1e-9) * 100.0;
            let _ = writeln!(text, "{name:<40} {calls:>6} {:>10.1} {share:>5.0}%", time.as_secs_f64() * 1000.0);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_name_is_one_line_and_the_rest_is_shown() {
        let mut steps = Steps::start();
        steps.add("read", Duration::from_millis(30));
        steps.add("draw", Duration::from_millis(10));
        steps.add("read", Duration::from_millis(30));
        assert_eq!(steps.measure("sum", || 2 + 2), 4);
        steps.spent.pop();
        let table = steps.table_of(Duration::from_millis(100));
        let lines: Vec<Vec<&str>> = table.lines().map(|line| line.split_whitespace().collect()).collect();
        assert_eq!(lines[1], ["read", "2", "60.0", "60%"]);
        assert_eq!(lines[2], ["draw", "1", "10.0", "10%"]);
        assert_eq!(lines[3], ["not", "covered", "1", "30.0", "30%"]);
    }
}
