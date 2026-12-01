//! Pure bounded download job queue state machine (zero I/O, deterministic transitions).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::args::DownloadSpec;

/// Unique monotonic job identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(pub u64);

/// Explicit job lifecycle state machine (no parallel boolean flags).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running {
        pct: Option<f32>,
        speed_bps: Option<f64>,
        eta_sec: Option<u64>,
    },
    Done {
        path: PathBuf,
    },
    Failed {
        code: String,
        message: String,
    },
    Cancelled,
}

/// Persisted & UI-visible download job record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadJob {
    pub id: JobId,
    pub title: String,
    pub spec: DownloadSpec,
    pub state: JobState,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Returned when pushing into a queue already at capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("download queue is full (cap reached)")]
pub struct QueueFull;

/// Bounded, concurrency-limited download queue (`default: max_concurrent=2, cap=500`).
#[derive(Debug, Clone)]
pub struct JobQueue {
    jobs: Vec<DownloadJob>,
    max_concurrent: usize,
    cap: usize,
    next_id: u64,
}

impl Default for JobQueue {
    fn default() -> Self {
        Self::new(2, 500)
    }
}

impl JobQueue {
    #[must_use]
    pub fn new(max_concurrent: usize, cap: usize) -> Self {
        Self {
            jobs: Vec::new(),
            max_concurrent: max_concurrent.max(1),
            cap: cap.max(1),
            next_id: 1,
        }
    }

    /// Hydrate persisted jobs from SQLite, resetting any `Running` jobs to `Queued`.
    pub fn hydrate(&mut self, mut jobs: Vec<DownloadJob>) {
        let max_id = jobs.iter().map(|j| j.id.0).max().unwrap_or(0);
        for j in &mut jobs {
            if matches!(j.state, JobState::Running { .. }) {
                j.state = JobState::Queued;
            }
        }
        jobs.truncate(self.cap);
        self.jobs = jobs;
        self.next_id = max_id.saturating_add(1).max(1);
    }

    #[must_use]
    pub fn jobs(&self) -> &[DownloadJob] {
        &self.jobs
    }

    #[must_use]
    pub fn running_count(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| matches!(j.state, JobState::Running { .. }))
            .count()
    }

    pub fn push(
        &mut self,
        title: String,
        spec: DownloadSpec,
        now: i64,
    ) -> Result<JobId, QueueFull> {
        if self.jobs.len() >= self.cap {
            return Err(QueueFull);
        }
        let id = JobId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.jobs.push(DownloadJob {
            id,
            title,
            spec,
            state: JobState::Queued,
            created_at: now,
            updated_at: now,
        });
        Ok(id)
    }

    /// Claim the next `Queued` job if `running_count < max_concurrent`.
    pub fn next_runnable(&mut self, now: i64) -> Option<(JobId, DownloadSpec)> {
        if self.running_count() >= self.max_concurrent {
            return None;
        }
        let job = self
            .jobs
            .iter_mut()
            .find(|j| matches!(j.state, JobState::Queued))?;
        job.state = JobState::Running {
            pct: None,
            speed_bps: None,
            eta_sec: None,
        };
        job.updated_at = now;
        Some((job.id, job.spec.clone()))
    }

    pub fn set_progress(
        &mut self,
        id: JobId,
        pct: Option<f32>,
        speed_bps: Option<f64>,
        eta_sec: Option<u64>,
        now: i64,
    ) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id)
            && matches!(job.state, JobState::Running { .. })
        {
            job.state = JobState::Running {
                pct,
                speed_bps,
                eta_sec,
            };
            job.updated_at = now;
        }
    }

    pub fn finish(&mut self, id: JobId, result: Result<PathBuf, (String, String)>, now: i64) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            if matches!(job.state, JobState::Cancelled) {
                return;
            }
            job.state = match result {
                Ok(path) => JobState::Done { path },
                Err((code, message)) => JobState::Failed { code, message },
            };
            job.updated_at = now;
        }
    }

    pub fn cancel(&mut self, id: JobId, now: i64) -> bool {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id)
            && matches!(job.state, JobState::Queued | JobState::Running { .. })
        {
            job.state = JobState::Cancelled;
            job.updated_at = now;
            return true;
        }
        false
    }

    pub fn retry(&mut self, id: JobId, now: i64) -> bool {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id)
            && matches!(job.state, JobState::Failed { .. } | JobState::Cancelled)
        {
            job.state = JobState::Queued;
            job.updated_at = now;
            return true;
        }
        false
    }

    #[must_use]
    pub fn get(&self, id: JobId) -> Option<&DownloadJob> {
        self.jobs.iter().find(|j| j.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::{AudioFormat, Preset};

    fn sample_spec(url: &str) -> DownloadSpec {
        DownloadSpec {
            url: url.into(),
            out_dir: PathBuf::from("/tmp"),
            preset: Preset::Audio {
                format: AudioFormat::Mp3,
            },
            embed_metadata: true,
            archive: None,
            no_playlist: true,
        }
    }

    #[test]
    fn enforces_concurrency_cap_cancel_and_retry_rules() {
        let mut q = JobQueue::new(2, 3);
        let j1 = q.push("One".into(), sample_spec("https://a"), 1).unwrap();
        let j2 = q.push("Two".into(), sample_spec("https://b"), 2).unwrap();
        let j3 = q.push("Three".into(), sample_spec("https://c"), 3).unwrap();
        assert_eq!(
            q.push("Four".into(), sample_spec("https://d"), 4),
            Err(QueueFull)
        );

        assert_eq!(q.next_runnable(5).unwrap().0, j1);
        assert_eq!(q.next_runnable(6).unwrap().0, j2);
        assert!(q.next_runnable(7).is_none()); // max_concurrent = 2

        assert!(q.cancel(j2, 8));
        assert_eq!(q.next_runnable(9).unwrap().0, j3);
        assert!(!q.retry(j3, 10)); // Running cannot retry
        assert!(q.retry(j2, 11)); // Cancelled can retry

        q.finish(j1, Err(("unavailable".into(), "gone".into())), 12);
        assert!(q.retry(j1, 13));
    }
}
