use crate::{
    agent::clean,
    config::{App, available, listening},
};
use anyhow::{Context, Result, ensure};
use std::{env, process::Command};

fn probe(bin: &str) -> Result<bool> {
    if !available(bin) {
        println!("- {bin}");
        return Ok(false);
    }
    let flag = match bin {
        "termux-wake-lock" => {
            println!("+ {bin} (PATH)");
            return Ok(true);
        }
        "chsrc" | "clash" | "mihomo" => "-v",
        "tmux" => "-V",
        _ => "--version",
    };
    let output = Command::new(bin)
        .arg(flag)
        .output()
        .with_context(|| format!("E_EXEC: {bin}"))?;
    let ok = output.status.success();
    let raw = if output.stdout.is_empty() {
        &output.stderr
    } else {
        &output.stdout
    };
    let first = clean(&String::from_utf8_lossy(raw))
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned();
    println!("{} {bin}  {first}", if ok { "+" } else { "!" });
    Ok(ok)
}

pub fn doctor(app: &App) -> Result<()> {
    ensure!(!rustix::process::geteuid().is_root(), "E_ROOT: exit su");
    let mut engine_ok = false;
    println!(
        "lyco-codex {} · {}-{} · {}\n{}",
        env!("CARGO_PKG_VERSION"),
        env::consts::OS,
        env::consts::ARCH,
        app.profile,
        app.root.display()
    );
    println!(
        "lyco-skill + lyco_dev · {} · proxy: {}",
        app.settings.engine().bin(),
        app.settings.proxy
    );
    for bin in [
        "git",
        "claude",
        "codex",
        "gh",
        "chsrc",
        "mihomo",
        "clash",
        "tmux",
        "termux-wake-lock",
    ] {
        let ok = probe(bin)?;
        if bin == app.settings.engine().bin() {
            engine_ok = ok;
        }
    }
    for p in &app.settings.ports {
        if listening(*p) {
            println!("TCP 127.0.0.1:{p}");
        }
    }
    ensure!(
        engine_ok,
        "E_ENGINE: install or repair {} (Termux: pkg upgrade)",
        app.settings.engine().bin()
    );
    Ok(())
}

pub fn tool(app: &App, name: &str, args: &[String]) -> Result<()> {
    let bin = match name {
        "clash" if available("mihomo") => "mihomo",
        _ => name,
    };
    let mut cmd = app.command(bin, &env::current_dir()?)?;
    if name == "clash" {
        // The provider itself must not be routed back into its own listener.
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
    }
    if name == "claude-desktop"
        && let Some(p) = cmd
            .get_envs()
            .find(|(k, _)| *k == "HTTPS_PROXY")
            .and_then(|(_, v)| v)
            .map(|v| v.to_owned())
    {
        cmd.arg(format!("--proxy-server={}", p.to_string_lossy()));
    }
    let status = cmd
        .args(args)
        .status()
        .with_context(|| format!("E_EXEC: {bin} · doctor"))?;
    ensure!(status.success(), "E_TOOL: {bin} {status}");
    Ok(())
}

pub fn background(app: &App, id: &str, attach: bool) -> Result<()> {
    let task = app.store.show(id)?;
    let name = format!("lyco-{id}");
    let mut cmd = Command::new("tmux");
    // Per-task server: no credentials or PATH from another profile's tmux server.
    cmd.args(["-L", &name, "-f", "/dev/null"]);
    if attach {
        cmd.args(["attach-session", "-t", &name]);
    } else {
        task.require_decision()?;
        ensure!(!rustix::process::geteuid().is_root(), "E_ROOT: exit su");
        ensure!(available(task.scope.engine.bin()), "E_ENGINE: doctor");
        app.settings.apply(&mut cmd)?;
        cmd.args(["new-session", "-d", "-s", &name, "-c"])
            .arg(&task.scope.dir)
            .arg(env::current_exe()?)
            .args(["run", id]);
    }
    let status = cmd
        .status()
        .context("E_TMUX: install tmux or run in foreground")?;
    ensure!(status.success(), "E_TMUX: {status}; logs {id}");
    if !attach {
        println!("tmux · lyco-codex attach {id} · lyco-codex logs {id}");
    }
    Ok(())
}

pub fn print_log(app: &App, id: &str) -> Result<()> {
    print!("{}", clean(&app.store.tail(id, app.settings.tail_bytes)?));
    Ok(())
}
