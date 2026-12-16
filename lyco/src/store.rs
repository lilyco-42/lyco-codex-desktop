use crate::{Phase, Task};
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::SystemTime,
};
use uuid::Uuid;

pub fn private_dir(path: &Path) -> Result<()> {
    ensure!(path.is_absolute(), "E_PATH: absolute state path required");
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(path)?;
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_dir()
            && meta.permissions().mode() & 0o077 == 0
            && meta.uid() == rustix::process::geteuid().as_raw(),
        "E_PRIVATE: use a private directory (0700) owned by the current user: {}",
        path.display()
    );
    Ok(())
}

pub fn atomic(file: &Path, content: &[u8]) -> Result<()> {
    let dir = file.parent().context("E_PATH: no parent")?;
    let tmp = dir.join(format!(".{}.tmp", Uuid::new_v4()));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(content)?;
    f.sync_all()?;
    fs::rename(&tmp, file)?;
    File::open(dir)?.sync_all()?;
    Ok(())
}

pub struct Store(pub PathBuf);
pub struct Job {
    pub task: Task,
    dir: PathBuf,
    _lock: File,
}

fn valid(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn lock(dir: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(dir.join("lock"))?;
    f.try_lock()
        .context("E_BUSY: task locked; use logs or attach")?;
    Ok(f)
}
impl Store {
    pub fn path(&self, id: &str) -> Result<PathBuf> {
        ensure!(valid(id), "E_ID: expected 12 hex digits");
        let dir = self.0.join(id);
        ensure!(dir.is_dir(), "E_ID: task {id} not found");
        private_dir(&dir)?;
        Ok(dir)
    }
    pub fn create(&self, task: Task) -> Result<Job> {
        ensure!(valid(&task.id), "E_ID");
        let dir = self.0.join(&task.id);
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        let job = Job {
            task,
            _lock: lock(&dir)?,
            dir,
        };
        job.save()?;
        Ok(job)
    }
    fn read(&self, id: &str) -> Result<Task> {
        let task: Task = serde_json::from_slice(&fs::read(self.path(id)?.join("task.json"))?)
            .context("E_STATE: invalid task.json")?;
        ensure!(
            task.id == id && task.scope.dir.is_absolute(),
            "E_STATE: task identity mismatch"
        );
        Ok(task)
    }
    pub fn open(&self, id: &str) -> Result<Job> {
        let dir = self.path(id)?;
        let guard = lock(&dir)?;
        let mut task = self.read(id)?;
        task.progress.phase = match task.progress.phase {
            Phase::Running => Phase::Interrupted,
            // A terminated verifier is not proof. Let the user re-run it without another model call.
            Phase::Checking => Phase::Failed,
            phase => phase,
        };
        Ok(Job {
            task,
            dir,
            _lock: guard,
        })
    }
    pub fn show(&self, id: &str) -> Result<Task> {
        let mut task = self.read(id)?;
        if matches!(task.progress.phase, Phase::Running | Phase::Checking)
            && let Ok(job) = self.open(id)
        {
            task = job.task;
        }
        Ok(task)
    }
    pub fn list(&self) -> Result<Vec<Task>> {
        let mut rows = vec![];
        for entry in fs::read_dir(&self.0)? {
            let entry = entry?;
            let id = entry.file_name().to_string_lossy().into_owned();
            let file = entry.path().join("task.json");
            if valid(&id) && file.is_file() {
                rows.push((file.metadata()?.modified()?, self.show(&id)?));
            }
        }
        rows.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
        Ok(rows.into_iter().map(|(_, task)| task).collect())
    }
    pub fn tail(&self, id: &str, bytes: u32) -> Result<String> {
        let path = self.path(id)?.join("events.log");
        if !path.try_exists()? {
            return Ok(String::new());
        }
        let mut f = File::open(path)?;
        f.seek(SeekFrom::Start(
            f.metadata()?.len().saturating_sub(bytes.into()),
        ))?;
        let mut buf = Vec::new();
        f.take(bytes.into()).read_to_end(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}
impl Job {
    pub fn save(&self) -> Result<()> {
        atomic(
            &self.dir.join("task.json"),
            &serde_json::to_vec_pretty(&self.task)?,
        )
    }
    pub fn log(&self, msg: &str) -> Result<()> {
        let mut f = OpenOptions::new()
            .mode(0o600)
            .append(true)
            .create(true)
            .open(self.dir.join("events.log"))?;
        writeln!(
            f,
            "[{}] {}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)?
                .as_secs(),
            msg
        )?;
        f.sync_data()?;
        Ok(())
    }
    pub fn phase(&mut self, p: Phase) -> Result<()> {
        self.task.progress.phase = p;
        self.save()?;
        self.log(&format!("{p:?}"))
    }
}
