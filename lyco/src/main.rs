mod ui;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use lyco_codex::{
    DEV, Decision, Engine, RESEARCH, Scope, Strategy, Task, agent,
    config::{App, port},
    text, tools,
};
use std::{
    env,
    io::{self, IsTerminal},
};

#[derive(Parser)]
#[command(
    version,
    about = "lyco-codex · Linux / Android Termux · 预研 → 决策 → 开发 → 验证"
)]
struct Cli {
    #[command(subcommand)]
    action: Option<Action>,
}
#[derive(Subcommand)]
enum Action {
    /// 交互工作台 / Terminal workspace
    Tui,
    /// 诊断工具和代理 / Inspect environment
    Doctor,
    /// 在当前目录立项 / Record scope and acceptance
    New {
        goal: String,
        #[arg(long)]
        accept: String,
        #[arg(long)]
        engine: Option<Engine>,
    },
    /// 任务列表 / List tasks
    List,
    /// 查看任务 / Print task JSON
    Show { id: String },
    /// 用 gh 检索候选 / Send 3–5 explicit public queries to GitHub
    Scan {
        id: String,
        #[arg(num_args=3..=5,required=true)]
        queries: Vec<String>,
    },
    /// 只读预研 / Research with a read-only agent
    Research { id: String },
    /// 记录决策 / Record two sources and rationale
    Decide {
        id: String,
        strategy: Strategy,
        source: String,
        alternative: String,
        roi: String,
    },
    /// 启动或按会话续跑 / Start or resume by exact session ID
    #[command(visible_alias = "resume")]
    Run {
        id: String,
        #[arg(long)]
        bg: bool,
        #[arg(long)]
        fresh: bool,
    },
    /// 回到后台任务 / Attach to tmux
    Attach { id: String },
    /// 追加交接笔记 / Save next checkpoint
    Note { id: String, message: String },
    /// 最近事件 / Recent activity
    Logs { id: String },
    /// 执行验收 / Run a check without a shell
    Verify {
        id: String,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// 规范 / Print embedded rules: lyco-skill | lyco-dev
    Rules {
        #[arg(value_parser=["lyco-skill","lyco-dev"])]
        name: String,
    },
    /// 仅子进程 / Child proxy: inherit | off | auto | PORT
    Proxy { value: Option<String> },
    /// GitHub CLI
    Gh {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// 换源工具 / chsrc
    Chsrc {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// 本机代理内核 / Mihomo or Clash
    Clash {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// 可选 Linux 桌面 / Claude Desktop Extra
    Desktop {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn execute(app: &mut App, action: Action) -> Result<()> {
    match action {
        Action::Tui => ui::start(app)?,
        Action::Doctor => tools::doctor(app)?,
        Action::New {
            goal,
            accept,
            engine,
        } => {
            let scope = Scope {
                goal,
                dir: env::current_dir()?,
                acceptance: accept,
                engine: engine.unwrap_or_else(|| app.settings.engine()),
            };
            let job = app.store.create(Task::new(scope)?)?;
            println!("{}", job.task.id);
        }
        Action::List => {
            for task in app.store.list()? {
                println!(
                    "{}\t{:?}\t{}\t{}",
                    task.id,
                    task.progress.phase,
                    task.scope.engine.bin(),
                    agent::clean(&task.scope.goal)
                );
            }
        }
        Action::Show { id } => println!("{}", serde_json::to_string_pretty(&app.store.show(&id)?)?),
        Action::Scan { id, queries } => {
            lyco_codex::scan::search(app, &app.store.open(&id)?, &queries)?
        }
        Action::Research { id } => agent::run(app, &mut app.store.open(&id)?, true)?,
        Action::Decide {
            id,
            strategy,
            source,
            alternative,
            roi,
        } => {
            let mut job = app.store.open(&id)?;
            job.task.decide(Decision {
                strategy,
                sources: [source, alternative],
                roi,
            })?;
            job.save()?;
        }
        Action::Run {
            id,
            bg: true,
            fresh: false,
        } => tools::background(app, &id, false)?,
        Action::Run {
            id,
            bg: true,
            fresh: true,
        } => anyhow::bail!("E_OPTIONS: use run {id} --fresh in foreground"),
        Action::Run {
            id,
            bg: false,
            fresh,
        } => {
            let mut job = app.store.open(&id)?;
            if fresh {
                job.log(&format!(
                    "previous session: {:?}",
                    job.task.progress.session
                ))?;
                job.task.progress.session = None;
            }
            agent::run(app, &mut job, false)?;
        }
        Action::Attach { id } => tools::background(app, &id, true)?,
        Action::Note { id, message } => {
            text(&message)?;
            let mut job = app.store.open(&id)?;
            job.log(&message)?;
            job.task.progress.note = message;
            job.save()?;
        }
        Action::Logs { id } => tools::print_log(app, &id)?,
        Action::Verify { id, command } => agent::verify(app, &mut app.store.open(&id)?, command)?,
        Action::Rules { name } => println!("{}", if name == "lyco-skill" { RESEARCH } else { DEV }),
        Action::Proxy { value } => {
            if let Some(v) = value {
                port(&v)?;
                app.settings.proxy = v;
                app.save()?;
            }
            println!("{}", app.settings.proxy);
        }
        Action::Gh { args } => tools::tool(app, "gh", &args)?,
        Action::Chsrc { args } => tools::tool(app, "chsrc", &args)?,
        Action::Clash { args } => tools::tool(app, "clash", &args)?,
        Action::Desktop { args } => tools::tool(app, "claude-desktop", &args)?,
    }
    Ok(())
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut app = App::load().context("lyco-codex")?;
    let action = cli.action.unwrap_or_else(|| {
        if io::stdout().is_terminal() {
            Action::Tui
        } else {
            Action::List
        }
    });
    execute(&mut app, action)
}
