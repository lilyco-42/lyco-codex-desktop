use crate::{DEV, Engine, Phase, RESEARCH, Task, config::App, store::Job};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};
use uuid::Uuid;

pub fn prompt(task: &Task, research: bool) -> Result<String> {
    let scope = &task.scope;
    let (rules, step) = if research {
        ensure!(task.decision.is_none(), "E_PHASE: research already closed");
        (
            RESEARCH,
            "Research only, never edit. Compare at least two candidates with HTTPS sources, maintenance dates, licenses and ROI. Report unavailable tools; do not invent evidence.",
        )
    } else {
        task.require_decision()?;
        (
            DEV,
            "Implement the recorded decision. Inspect current changes first; preserve work. Follow lyco_dev. Report tests, outstanding risks, and a concrete next checkpoint. Do not claim verification on failure.",
        )
    };
    let decision = serde_json::to_string(&task.decision)?;
    Ok(format!(
        "{rules}\n\nLYCO TASK {}\nGoal: {}\nAcceptance: {}\nDecision: {decision}\nCheckpoint: {}\n{step}\nScope override: NO commit, push, release, merge, destructive or privileged action without separate explicit permission. Do not change lyco task state. The operator handles delivery and external approval.\n",
        task.id, scope.goal, scope.acceptance, task.progress.note
    ))
}

fn command(app: &App, t: &Task, research: bool) -> Result<Command> {
    let mut cmd = app.command(t.scope.engine.bin(), &t.scope.dir)?;
    let session = t.progress.session.filter(|_| !research);
    match t.scope.engine {
        Engine::Codex => {
            cmd.args([
                "exec",
                "--json",
                "--sandbox",
                if research {
                    "read-only"
                } else {
                    "workspace-write"
                },
            ]);
            if let Some(id) = session {
                cmd.arg("resume").arg(id.to_string());
            }
            cmd.arg("-");
        }
        Engine::Claude => {
            cmd.args(["-p", "--verbose", "--output-format", "stream-json"]);
            if research {
                cmd.args([
                    "--tools",
                    "Read,Glob,Grep,WebSearch,WebFetch",
                    "--permission-mode",
                    "plan",
                ]);
            } else {
                cmd.args(["--permission-mode", "acceptEdits"]);
            }
            if let Some(id) = session {
                cmd.arg("--resume").arg(id.to_string());
            }
        }
    }
    Ok(cmd)
}

// External, extensible wire DTOs. Never store tool arguments, raw streams or reasoning.
#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    thread_id: Option<Uuid>,
    #[serde(default)]
    session_id: Option<Uuid>,
    item: Option<Item>,
    result: Option<String>,
    is_error: Option<bool>,
    subtype: Option<String>,
}
#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

pub fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect()
}

fn handle(job: &mut Job, event: Event, research: bool) -> Result<bool> {
    let engine = job.task.scope.engine;
    let id = match engine {
        Engine::Claude => event.session_id,
        Engine::Codex => event.thread_id,
    };
    if !research && let Some(id) = id {
        if let Some(old) = job.task.progress.session {
            ensure!(old == id, "E_SESSION: unexpected session id");
        } else {
            job.task.progress.session = Some(id);
            job.save()?;
        }
    }
    let mut done = false;
    let msg = match (engine, event.kind.as_str()) {
        (Engine::Claude, "result") => {
            done = event.is_error == Some(false) && event.subtype.as_deref() == Some("success");
            event.result
        }
        (Engine::Codex, "item.completed") => event
            .item
            .filter(|i| i.kind == "agent_message")
            .and_then(|i| i.text),
        (Engine::Codex, "turn.completed") => {
            done = true;
            None
        }
        (Engine::Codex, "turn.failed") => bail!("E_ENGINE: turn.failed"),
        _ => None,
    };
    if let Some(msg) = msg {
        let msg = clean(&msg);
        job.log(&msg)?;
        println!("{msg}");
    }
    Ok(done)
}

fn stream(mut cmd: Command, job: &mut Job, input: &str, research: bool) -> Result<()> {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| format!("E_EXEC: {} · doctor", job.task.scope.engine.bin()))?;
    let mut read = || -> Result<bool> {
        child
            .stdin
            .take()
            .context("E_PIPE: stdin")?
            .write_all(input.as_bytes())?;
        let out = child.stdout.take().context("E_PIPE: stdout")?;
        let mut done = false;
        for line in BufReader::new(out).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let event = serde_json::from_str(&line).context("E_PROTOCOL: expected agent JSONL")?;
            done |= handle(job, event, research)?;
        }
        Ok(done)
    };
    let result = read();
    if result.is_err() && child.try_wait()?.is_none() {
        child.kill()?;
    }
    let status = child.wait()?;
    ensure!(
        result? && status.success(),
        "E_ENGINE: incomplete turn ({status}); check login, connectivity and permissions"
    );
    ensure!(
        research || job.task.progress.session.is_some(),
        "E_PROTOCOL: missing session ID"
    );
    Ok(())
}

pub fn run(app: &App, job: &mut Job, research: bool) -> Result<()> {
    let mut input = prompt(&job.task, research)?;
    if research {
        input.push_str(&crate::scan::evidence(app, job)?);
    }
    let cmd = command(app, &job.task, research)?;
    if !research {
        job.task.progress.proof = None;
        job.phase(Phase::Running)?;
    }
    job.log(if research { "research" } else { "run" })?;
    let result = stream(cmd, job, &input, research);
    if let Err(err) = &result {
        job.log(&format!("{err:#}"))?;
    }
    if !research {
        job.phase(if result.is_ok() {
            Phase::Review
        } else {
            Phase::Interrupted
        })?;
    }
    result
}

pub fn verify(app: &App, job: &mut Job, argv: Vec<String>) -> Result<()> {
    job.task.can_verify()?;
    let (program, args) = argv
        .split_first()
        .context("E_VERIFY: verify ID -- PROGRAM [ARGS]")?;
    let mut cmd = app.command(program, &job.task.scope.dir)?;
    job.task.progress.proof = None;
    job.phase(Phase::Checking)?;
    job.log(&format!("verify {argv:?}"))?;
    let status = cmd.args(args).status();
    if matches!(&status,Ok(s) if s.success()) {
        job.task.progress.proof = Some(argv);
        job.phase(Phase::Verified)?;
    } else {
        job.phase(Phase::Failed)?;
        job.log(&format!("{status:?}"))?;
        bail!("E_VERIFY: {}", status.context("start verification")?);
    }
    Ok(())
}
