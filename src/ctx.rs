//! The shared application core handed to the UI, the server and every job.

use crate::db::Db;
use crate::jobs::JobManager;
use crate::settings::AppSettings;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock, Weak};

pub struct Core {
    pub db: Db,
    pub jobs: JobManager,
    pub data_dir: PathBuf,
    settings: RwLock<AppSettings>,
    pub server_status: Mutex<String>,
    /// Address of the built-in web app (None when the server is off).
    pub server_url: Mutex<Option<String>>,
    pub update_available: Mutex<Option<String>>,
    /// The core's own Arc, so a job queued from `&Core` can keep it alive.
    me: Weak<Core>,
}

pub type CoreRef = Arc<Core>;

impl Core {
    pub fn new(db: Db, data_dir: PathBuf, workers: usize) -> CoreRef {
        let settings = AppSettings::load(&db);
        let jobs = JobManager::new(workers);
        let db2 = db.clone();
        jobs.set_on_finish(move |j| {
            let _ = db2.with(|c| {
                c.execute(
                    "INSERT INTO job_log(kind,title,status,started_at,finished_at,message) VALUES(?1,?2,?3,?4,?5,?6)",
                    rusqlite::params![j.kind, j.title, j.status.label(), j.queued_at.to_rfc3339(), crate::db::now(), j.message],
                )?;
                c.execute("DELETE FROM job_log WHERE id < (SELECT MAX(id) - 2000 FROM job_log)", [])
            });
            crate::db::bump_version();
        });
        Arc::new_cyclic(|me| Core {
            db,
            jobs,
            data_dir,
            settings: RwLock::new(settings),
            server_status: Mutex::new(String::new()),
            server_url: Mutex::new(None),
            update_available: Mutex::new(None),
            me: me.clone(),
        })
    }

    /// An owned handle to this core (for work that outlives the caller's borrow).
    pub fn arc(&self) -> CoreRef {
        self.me
            .upgrade()
            .expect("the core is alive while it is borrowed")
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.read().unwrap().clone()
    }

    pub fn save_settings(&self, s: AppSettings) -> Result<(), String> {
        s.save(&self.db)?;
        *self.settings.write().unwrap() = s;
        Ok(())
    }

    pub fn thumbs_dir(&self) -> PathBuf {
        crate::imaging::thumb_dir(&self.data_dir)
    }

    /// Creates a core in a temporary folder (tests).
    #[cfg(test)]
    pub fn for_test(dir: &std::path::Path) -> CoreRef {
        let db = Db::open(&dir.join("t.db")).unwrap();
        Core::new(db, dir.to_path_buf(), 2)
    }
}
