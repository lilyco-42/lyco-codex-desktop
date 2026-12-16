use anyhow::Result;
use lyco_codex::{
    Decision, Engine, Phase, Scope, Strategy, Task, agent,
    config::{DEFAULT, Settings, port},
    store::{Store, private_dir},
};
use std::{env, fs};
use uuid::Uuid;

fn sample() -> Result<Task> {
    Task::new(Scope {
        engine: Engine::Codex,
        dir: env::current_dir()?,
        goal: "test".into(),
        acceptance: "cargo test".into(),
    })
}

#[test]
fn prompt_requires_gate() -> Result<()> {
    let mut t = sample()?;
    assert!(agent::prompt(&t, false).is_err());
    assert!(agent::prompt(&t, true)?.contains("预研先行"));
    t.decide(Decision {
        strategy: Strategy::Adopt,
        sources: ["https://a.example".into(), "https://b.example".into()],
        roi: "reuse".into(),
    })?;
    assert!(agent::prompt(&t, true).is_err());
    assert!(agent::prompt(&t, false)?.contains("lyco_dev"));
    assert!(t.can_verify().is_err());
    Ok(())
}

#[test]
fn recover_after_lost_worker() -> Result<()> {
    let path = env::temp_dir().join(Uuid::new_v4().to_string());
    private_dir(&path)?;
    let store = Store(path);
    let mut job = store.create(sample()?)?;
    let id = job.task.id.clone();
    job.phase(Phase::Running)?;
    assert_eq!(store.show(&id)?.progress.phase, Phase::Running);
    assert!(store.open(&id).is_err());
    drop(job);
    assert_eq!(store.show(&id)?.progress.phase, Phase::Interrupted);
    store.open(&id)?.phase(Phase::Checking)?;
    assert_eq!(store.show(&id)?.progress.phase, Phase::Failed);
    fs::remove_dir_all(store.0)?;
    Ok(())
}

#[test]
fn closed_configuration_and_terminal_safety() -> Result<()> {
    let _: Settings = toml::from_str(DEFAULT)?;
    assert!(toml::from_str::<Settings>(&format!("{DEFAULT}\nunknown=true")).is_err());
    for invalid in ["0", "65536", "-1", "proxy.example", "http://127.0.0.1:7890"] {
        assert!(port(invalid).is_err());
    }
    assert_eq!(port("7897")?, Some(7897));
    assert_eq!(agent::clean("\x1b[2J任务\n"), "[2J任务\n");
    Ok(())
}
