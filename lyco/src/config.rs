use crate::{
    Engine,
    store::{Store, atomic, private_dir},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    net::{Ipv4Addr, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

pub const DEFAULT: &str = include_str!("../defaults.toml");
#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Auto,
    Zh,
    En,
}
#[derive(Debug, Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Preferred {
    Auto,
    Claude,
    Codex,
}

// TOML DTO mirrors defaults.toml; only known keys are valid.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub engine: Preferred,
    pub proxy: String,
    pub ports: Vec<u16>,
    pub tail_bytes: u32,
    pub language: Language,
}
pub struct App {
    pub store: Store,
    pub settings: Settings,
    pub profile: String,
    pub root: PathBuf,
}
pub fn available(bin: &str) -> bool {
    env::var_os("PATH").is_some_and(|p| {
        env::split_paths(&p).any(|d| {
            d.is_absolute()
                && d.join(bin)
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}
pub fn port(value: &str) -> Result<Option<u16>> {
    match value {
        "auto" | "off" | "inherit" => Ok(None),
        _ => {
            let n = value
                .parse::<u16>()
                .context("E_PROXY: inherit | off | auto | <port>")?;
            ensure!(n > 0, "E_PROXY: zero port");
            Ok(Some(n))
        }
    }
}
pub fn listening(p: u16) -> bool {
    TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, p).into(), Duration::from_millis(200)).is_ok()
}
impl Settings {
    pub fn engine(&self) -> Engine {
        match self.engine {
            Preferred::Codex => Engine::Codex,
            Preferred::Claude => Engine::Claude,
            Preferred::Auto
                if available("claude") && (!cfg!(target_os = "android") || !available("codex")) =>
            {
                Engine::Claude
            }
            Preferred::Auto => Engine::Codex,
        }
    }
    pub fn language(&self) -> Language {
        if self.language != Language::Auto {
            return self.language;
        }
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|k| env::var(k).ok())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        if locale.starts_with("en") {
            Language::En
        } else {
            Language::Zh
        }
    }
    pub fn apply(&self, cmd: &mut Command) -> Result<()> {
        if self.proxy == "inherit" {
            return Ok(());
        }
        for key in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            cmd.env_remove(key);
        }
        if self.proxy == "off" {
            return Ok(());
        }
        let p = match port(&self.proxy)? {
            Some(p) => p,
            None => self
                .ports
                .iter()
                .copied()
                .find(|p| listening(*p))
                .context("E_PROXY: no local Clash port; proxy off or start Mihomo")?,
        };
        let proxy = format!("http://127.0.0.1:{p}");
        for key in ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"] {
            cmd.env(key, &proxy);
        }
        let bypass = env::var("NO_PROXY")
            .or_else(|_| env::var("no_proxy"))
            .unwrap_or_default();
        let bypass = format!("localhost,127.0.0.1,::1,{bypass}");
        cmd.env("NO_PROXY", &bypass).env("no_proxy", bypass);
        Ok(())
    }
}
impl App {
    pub fn load() -> Result<Self> {
        let profile = env::var("CLAUDE_PROFILE").unwrap_or_else(|_| "default".into());
        ensure!(
            !profile.is_empty()
                && profile
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)),
            "E_PROFILE: invalid CLAUDE_PROFILE"
        );
        let root = match env::var_os("LYCO_HOME") {
            Some(base) => PathBuf::from(base),
            None => PathBuf::from(env::var_os("HOME").context("E_HOME: set HOME or LYCO_HOME")?)
                .join(".local/state/lyco-codex"),
        }
        .join(&profile);
        private_dir(&root)?;
        let store = Store(root.join("tasks"));
        private_dir(&store.0)?;
        let path = root.join("config.toml");
        let raw = if path.try_exists()? {
            fs::read_to_string(&path)?
        } else {
            DEFAULT.into()
        };
        let settings: Settings =
            toml::from_str(&raw).with_context(|| format!("E_CONFIG: {}", path.display()))?;
        port(&settings.proxy)?;
        ensure!(
            !settings.ports.contains(&0) && (1..=1048576).contains(&settings.tail_bytes),
            "E_CONFIG: ports or tail_bytes"
        );
        Ok(Self {
            store,
            settings,
            profile,
            root,
        })
    }
    pub fn save(&self) -> Result<()> {
        atomic(
            &self.root.join("config.toml"),
            toml::to_string_pretty(&self.settings)?.as_bytes(),
        )
    }
    pub fn command(&self, bin: &str, dir: &Path) -> Result<Command> {
        if rustix::process::geteuid().is_root() {
            bail!("E_ROOT: run agents and tools as the Termux / desktop user, not su");
        }
        let mut cmd = Command::new(bin);
        cmd.current_dir(dir);
        if self.profile != "default" && env::var_os("CLAUDE_CONFIG_DIR").is_none() {
            cmd.env(
                "CLAUDE_CONFIG_DIR",
                PathBuf::from(env::var_os("HOME").context("E_HOME")?)
                    .join(format!(".claude-{}", self.profile)),
            );
        }
        if !matches!(bin, "mihomo" | "clash") {
            self.settings.apply(&mut cmd)?;
        }
        Ok(cmd)
    }
}
