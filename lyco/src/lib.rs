pub mod agent;
pub mod config;
pub mod scan;
pub mod store;
pub mod tools;

use anyhow::{Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use url::Url;
use uuid::Uuid;

pub const RESEARCH: &str = include_str!("../policies/lyco.md");
pub const DEV: &str = include_str!("../policies/lyco_dev.md");

#[derive(Debug, Copy, Clone, Serialize, Deserialize, ValueEnum, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Claude,
    Codex,
}
impl Engine {
    pub fn bin(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    Adopt,
    Fork,
    Build,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub strategy: Strategy,
    pub sources: [String; 2],
    pub roi: String,
}
impl Decision {
    pub fn validate(&self) -> Result<()> {
        let [a, b] = &self.sources;
        let normalize = |s: &str| -> Result<Url> {
            let mut u = Url::parse(s)?;
            ensure!(
                u.scheme() == "https"
                    && u.host().is_some()
                    && u.username().is_empty()
                    && u.password().is_none(),
                "E_SOURCE: HTTPS URL required"
            );
            u.set_fragment(None);
            u.set_query(None);
            Ok(u)
        };
        ensure!(
            normalize(a)? != normalize(b)?,
            "E_SOURCE: two distinct sources required"
        );
        text(&self.roi)
    }
}

pub fn text(s: &str) -> Result<()> {
    ensure!(
        !s.trim().is_empty() && !s.contains('\0'),
        "E_INPUT: empty or invalid text"
    );
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub dir: PathBuf,
    pub goal: String,
    pub acceptance: String,
    pub engine: Engine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Research,
    Ready,
    Running,
    Interrupted,
    Review,
    Checking,
    Failed,
    Verified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub phase: Phase,
    pub session: Option<Uuid>,
    pub note: String,
    pub proof: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub scope: Scope,
    pub decision: Option<Decision>,
    pub progress: Progress,
}
impl Task {
    pub fn new(scope: Scope) -> Result<Self> {
        text(&scope.goal)?;
        text(&scope.acceptance)?;
        ensure!(
            scope.dir.is_absolute() && scope.dir.is_dir(),
            "E_DIR: invalid workspace"
        );
        Ok(Self {
            id: Uuid::new_v4().simple().to_string()[..12].to_owned(),
            scope,
            decision: None,
            progress: Progress {
                phase: Phase::Research,
                session: None,
                note: String::new(),
                proof: None,
            },
        })
    }
    pub fn decide(&mut self, choice: Decision) -> Result<()> {
        ensure!(
            self.progress.phase == Phase::Research,
            "E_PHASE: decision already recorded"
        );
        choice.validate()?;
        self.decision = Some(choice);
        self.progress.phase = Phase::Ready;
        Ok(())
    }
    pub fn require_decision(&self) -> Result<()> {
        self.decision
            .as_ref()
            .ok_or_else(|| {
                anyhow::anyhow!("E_GATE: decide <id> <adopt|fork|build> <url1> <url2> <ROI>")
            })?
            .validate()
    }
    pub fn can_verify(&self) -> Result<()> {
        self.require_decision()?;
        ensure!(
            matches!(
                self.progress.phase,
                Phase::Review | Phase::Failed | Phase::Verified
            ),
            "E_GATE: run successfully before verify"
        );
        Ok(())
    }
}
