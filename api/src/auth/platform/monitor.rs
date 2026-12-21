//! Process-local task telemetry. Only fixed identifiers and counters leave
//! the server. In particular, never persist provider or database errors here.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Collections,
    Campaigns,
    Retention,
    Bank,
    Channels,
}

impl Task {
    pub fn seconds(self) -> u64 {
        match self {
            Self::Campaigns => 30,
            Self::Collections | Self::Bank => 60,
            Self::Retention => 3600,
            // The Linux service wakes a minute after the previous run ended.
            Self::Channels => 300,
        }
    }
}

#[derive(Default, Clone, Copy, Serialize)]
struct Activity {
    last_start: i64,
    last_end: i64,
    last_success: i64,
    errors: u64,
    consecutive: u64,
    runs: u64,
    active: u64,
}

impl Activity {
    fn start(&mut self, time: i64) {
        self.last_start = time;
        self.active += 1;
    }
    fn finish(&mut self, time: i64, ok: bool) {
        self.last_end = time;
        self.active = self.active.saturating_sub(1);
        self.runs += 1;
        if ok {
            self.last_success = time;
            self.consecutive = 0;
        } else {
            self.errors += 1;
            self.consecutive += 1;
        }
    }
    fn state(&self, task: Task, enabled: bool, since: i64, time: i64) -> &'static str {
        if !enabled {
            return "off";
        }
        let interval = task.seconds() as i64;
        let tolerance = if task == Task::Channels {
            interval
        } else {
            interval + interval.clamp(60, 300)
        };
        if time - self.last_start.max(self.last_end).max(since) > tolerance {
            return "late";
        }
        if self.active > 0 {
            return "running";
        }
        if self.consecutive > 0 {
            return "failed";
        }
        if self.last_end == 0 {
            return "waiting";
        }
        "ok"
    }
}

#[derive(Clone, Default)]
pub struct Monitor(Arc<Mutex<BTreeMap<Task, Activity>>>);
struct Running<'a> {
    monitor: &'a Monitor,
    task: Task,
    ok: bool,
}
impl Drop for Running<'_> {
    fn drop(&mut self) {
        if let Ok(mut map) = self.monitor.0.lock() {
            map.entry(self.task).or_default().finish(now(), self.ok);
        }
    }
}
impl Monitor {
    // No lock is held during the job itself. If a scheduled task stops,
    // a missing completion will become visible as a late cycle.
    pub async fn observe<T, E>(
        &self,
        task: Task,
        future: impl Future<Output = std::result::Result<T, E>>,
    ) -> std::result::Result<T, E> {
        if let Ok(mut map) = self.0.lock() {
            map.entry(task).or_default().start(now());
        }
        let mut running = Running {
            monitor: self,
            task,
            ok: false,
        };
        let result = future.await;
        running.ok = result.is_ok();
        result
    }
    pub(super) fn overview(&self, since: i64, production: bool) -> Result<Value> {
        let time = now();
        let data = self.0.lock().map_err(fail)?;
        let rows = [
            Task::Collections,
            Task::Campaigns,
            Task::Retention,
            Task::Bank,
            Task::Channels,
        ]
        .into_iter()
        .map(|task| {
            let enabled = match task {
                Task::Bank => production && std::env::var_os("FILA_N43_DIR").is_some(),
                Task::Channels => std::env::var("FILA_RELAY_KEY").is_ok_and(|s| s.len() >= 32),
                _ => true,
            };
            let record = data.get(&task).copied().unwrap_or_default();
            json!({"task":task,"state":record.state(task,enabled,since,time),"activity":record})
        })
        .collect::<Vec<_>>();
        Ok(json!({"at":time,"rows":rows}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_disabled_waiting_stalled_failed_and_recovered_jobs() {
        let task = Task::Collections;
        let mut a = Activity::default();
        assert_eq!(a.state(task, false, 1000, 1300), "off");
        assert_eq!(a.state(task, true, 1000, 1001), "waiting");
        assert_eq!(a.state(task, true, 1000, 1121), "late");
        a.start(1130);
        assert_eq!(a.state(task, true, 1000, 1131), "running");
        assert_eq!(a.state(task, true, 1000, 1251), "late");
        a.finish(1255, false);
        assert_eq!(a.state(task, true, 1000, 1256), "failed");
        a.start(1260);
        a.finish(1261, true);
        assert_eq!(a.state(task, true, 1000, 1263), "ok");
        assert_eq!(
            (a.runs, a.errors, a.consecutive, a.last_success),
            (2, 1, 0, 1261)
        );
    }
}
