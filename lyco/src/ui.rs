use super::{Action, execute};
use anyhow::{Context, Result, ensure};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use lyco_codex::{
    Phase, Strategy, Task,
    agent::clean,
    config::{App, Language},
};
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};
use serde::Deserialize;
use std::{
    io::{self, IsTerminal, Write},
    time::Duration,
};

#[derive(Deserialize)]
struct Labels {
    zh: Copybook,
    en: Copybook,
}
// Locale schema, in the same order as the prompts and Phase enum.
#[derive(Deserialize)]
struct Copybook {
    fields: [String; 9],
    phases: [String; 8],
    keys: String,
    editor: String,
    back: String,
    empty: String,
    activity: String,
    info: String,
    confirm: String,
    search: String,
}
#[derive(Default)]
struct View {
    index: usize,
    logs: bool,
    selected: Option<String>,
    scroll: u16,
}
struct Screen<'a> {
    labels: &'a Copybook,
    app: &'a App,
    tasks: &'a [Task],
    detail: String,
    logo: &'a [Line<'static>],
}

fn logo_lines(data: &str) -> Result<Vec<Line<'static>>> {
    let pixels: Vec<Vec<Option<String>>> = serde_json::from_str(data)?;
    ensure!(
        !pixels.is_empty() && pixels.len() <= 16,
        "Logo height must be 1–16 pixels"
    );
    let width = pixels[0].len();
    ensure!(
        (1..=32).contains(&width) && pixels.iter().all(|row| row.len() == width),
        "Logo rows must have the same width (1–32 pixels)"
    );
    let colors = pixels
        .iter()
        .flatten()
        .map(|pixel| {
            let Some(hex) = pixel else {
                return Ok(Color::Reset);
            };
            ensure!(
                hex.len() == 7
                    && hex.starts_with('#')
                    && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()),
                "Logo colors must be #RRGGBB or null"
            );
            let rgb = u32::from_str_radix(&hex[1..], 16)?;
            Ok(Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((0..pixels.len())
        .step_by(2)
        .map(|y| {
            Line::from(
                (0..width)
                    .map(|x| {
                        let top = colors[y * width + x];
                        let bottom = colors
                            .get((y + 1) * width + x)
                            .copied()
                            .unwrap_or(Color::Reset);
                        match (top, bottom) {
                            (Color::Reset, Color::Reset) => Span::raw(" "),
                            (Color::Reset, color) => "▄".fg(color),
                            (color, Color::Reset) => "▀".fg(color),
                            (top, bottom) => "▀".fg(top).bg(bottom),
                        }
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect())
}

fn detail(app: &App, task: &Task, l: &Copybook, logs: bool) -> Result<String> {
    if logs {
        return Ok(clean(&app.store.tail(&task.id, app.settings.tail_bytes)?));
    }
    let scope = &task.scope;
    let mut result = format!(
        "{} / {}\n{}\n{}\n{}: {}",
        task.id,
        scope.engine.bin(),
        scope.dir.display(),
        scope.goal,
        l.fields[1],
        scope.acceptance
    );
    if let Some(d) = &task.decision {
        result.push_str(&format!(
            "\n{:?}: {}\n{}\n{}",
            d.strategy, d.roi, d.sources[0], d.sources[1]
        ));
    }
    if !task.progress.note.is_empty() {
        result.push_str(&format!("\n{}: {}", l.fields[6], task.progress.note));
    }
    if let Some(proof) = &task.progress.proof {
        result.push_str(&format!("\n✓ {proof:?}"));
    }
    Ok(clean(&result))
}
fn draw(f: &mut Frame, view: &View, screen: &Screen) {
    let area = f.area();
    let l = screen.labels;
    let bar = Line::from(vec![
        " lyco-codex ".black().on_cyan().bold(),
        format!(
            " {} / {}",
            screen.app.settings.engine().bin(),
            screen.app.settings.proxy
        )
        .cyan(),
    ]);
    let keys = Paragraph::new(l.keys.as_str())
        .wrap(Wrap { trim: true })
        .cyan();
    let rows = (Line::from(l.keys.as_str())
        .width()
        .div_ceil(usize::from(area.width.max(1)))
        + 1)
    .min(6) as u16;
    let logo = if area.height >= screen.logo.len() as u16 + rows + 4
        && screen
            .logo
            .first()
            .is_some_and(|line| line.width() <= usize::from(area.width))
    {
        screen.logo
    } else {
        &[]
    };
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(2 + logo.len() as u16),
        Constraint::Min(2),
        Constraint::Length(rows),
    ])
    .areas(area);
    f.render_widget(bar, header);
    if !logo.is_empty() {
        f.render_widget(
            Text::from(logo.to_vec()),
            Rect::new(header.x, header.y + 2, header.width, logo.len() as u16),
        );
    }
    f.render_widget(keys, footer);
    if screen.tasks.is_empty() {
        f.render_widget(
            Paragraph::new(l.empty.as_str()).wrap(Wrap { trim: true }),
            body,
        );
        return;
    }
    let [queue, detail] = if body.width >= 84 {
        Layout::horizontal([Constraint::Percentage(40), Constraint::Fill(1)]).areas(body)
    } else {
        Layout::vertical([Constraint::Percentage(35), Constraint::Fill(1)]).areas(body)
    };
    let items = screen.tasks.iter().map(|t| {
        let phase = t.progress.phase;
        let color = match phase {
            Phase::Verified => Color::Green,
            Phase::Interrupted | Phase::Failed => Color::Red,
            Phase::Running | Phase::Checking => Color::Cyan,
            _ => Color::Yellow,
        };
        ListItem::new(Line::from(vec![
            Span::styled(&l.phases[phase as usize], Style::new().fg(color)),
            Span::raw(format!("  {}", clean(&t.scope.goal))),
        ]))
    });
    let queue_list = List::new(items)
        .highlight_symbol("▸ ")
        .highlight_style(Style::default().bold().reversed());
    f.render_stateful_widget(
        queue_list,
        queue,
        &mut ListState::default().with_selected(Some(view.index)),
    );
    let title = if view.logs { &l.activity } else { &l.info };
    let block = Block::default()
        .borders(Borders::TOP)
        .title(format!(" {title} "))
        .border_style(Style::new().cyan());
    let pane = Paragraph::new(screen.detail.as_str())
        .wrap(Wrap { trim: false })
        .block(block);
    let end = pane
        .line_count(detail.width)
        .saturating_sub(usize::from(detail.height))
        .min(u16::MAX as usize) as u16;
    let start = if view.logs {
        end.saturating_sub(view.scroll)
    } else {
        view.scroll.min(end)
    };
    f.render_widget(pane.scroll((start, 0)), detail);
}

fn select(app: &App, l: &Copybook, view: &mut View) -> Result<Option<char>> {
    let logo = if let Some(path) = std::env::var_os("LYCO_LOGO") {
        use std::io::Read;
        let mut data = String::new();
        std::fs::File::open(&path)
            .context("Open LYCO_LOGO")?
            .take(8193)
            .read_to_string(&mut data)?;
        ensure!(data.len() <= 8192, "LYCO_LOGO exceeds 8 KiB");
        logo_lines(&data).context("Parse LYCO_LOGO")?
    } else {
        Vec::new()
    };
    let mut terminal = ratatui::init();
    let result = (|| loop {
        let tasks = app.store.list()?;
        if let Some(row) = tasks
            .iter()
            .position(|t| Some(&t.id) == view.selected.as_ref())
        {
            view.index = row;
        }
        view.index = view.index.min(tasks.len().saturating_sub(1));
        let body = tasks
            .get(view.index)
            .map(|t| detail(app, t, l, view.logs))
            .transpose()?
            .unwrap_or_default();
        terminal.draw(|f| {
            draw(
                f,
                view,
                &Screen {
                    labels: l,
                    app,
                    tasks: &tasks,
                    detail: body,
                    logo: &logo,
                },
            )
        })?;
        if !event::poll(Duration::from_secs(1))? {
            continue;
        }
        let Event::Key(k) = event::read()? else {
            continue;
        };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        match k.code {
            KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyCode::Down | KeyCode::Char('j') => {
                view.index = (view.index + 1).min(tasks.len().saturating_sub(1))
            }
            KeyCode::Up | KeyCode::Char('k') => view.index = view.index.saturating_sub(1),
            KeyCode::Char(c @ ('[' | ']')) => {
                view.scroll = if (c == ']') != view.logs {
                    view.scroll.saturating_add(3)
                } else {
                    view.scroll.saturating_sub(3)
                };
                continue;
            }
            KeyCode::Char('l') | KeyCode::Enter => view.logs = !view.logs,
            KeyCode::Char(ch)
                if "np".contains(ch) || (!tasks.is_empty() && "srdxbavi".contains(ch)) =>
            {
                view.selected = tasks.get(view.index).map(|t| t.id.clone());
                return Ok(Some(ch));
            }
            _ => continue,
        }
        view.scroll = 0;
        view.selected = tasks.get(view.index).map(|t| t.id.clone());
    })();
    ratatui::restore();
    result
}

fn ask(label: &str) -> Result<String> {
    print!("{label}\n› ");
    io::stdout().flush()?;
    let mut buf = String::new();
    io::stdin().read_line(&mut buf)?;
    let v = buf.trim();
    ensure!(!v.is_empty() && !v.contains('\x1b'), "E_CANCEL");
    Ok(v.to_owned())
}
fn action(key: char, id: String, l: &Copybook) -> Result<Action> {
    let field = |i: usize| ask(&l.fields[i]);
    if "rxb".contains(key) {
        ensure!(ask(&l.confirm)? == "yes", "E_CANCEL");
    }
    Ok(match key {
        'n' => Action::New {
            goal: field(0)?,
            accept: field(1)?,
            engine: None,
        },
        'p' => Action::Proxy {
            value: Some(field(8)?),
        },
        'i' => Action::Note {
            id,
            message: field(6)?,
        },
        'd' => Action::Decide {
            id,
            strategy: <Strategy as clap::ValueEnum>::from_str(&field(2)?, true)
                .map_err(anyhow::Error::msg)?,
            source: field(3)?,
            alternative: field(4)?,
            roi: field(5)?,
        },
        'v' => Action::Verify {
            id,
            command: shlex::split(&field(7)?).context("E_QUOTES")?,
        },
        's' => Action::Scan {
            id,
            queries: ask(&l.search)?
                .split(';')
                .map(|v| v.trim().to_owned())
                .collect(),
        },
        'r' => Action::Research { id },
        'a' => Action::Attach { id },
        'x' | 'b' => Action::Run {
            id,
            bg: key == 'b',
            fresh: false,
        },
        _ => anyhow::bail!("E_KEY"),
    })
}
pub fn start(app: &mut App) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "E_TTY: use list or show"
    );
    let labels: Labels = toml::from_str(include_str!("../ui.toml"))?;
    let l = if app.settings.language() == Language::Zh {
        labels.zh
    } else {
        labels.en
    };
    let mut v = View::default();
    while let Some(key) = select(app, &l, &mut v)? {
        let id = v.selected.clone().unwrap_or_default();
        println!("lyco-codex  {id}  /  {}", l.editor);
        if let Err(err) = action(key, id, &l).and_then(|a| execute(app, a)) {
            eprintln!("{err:#}");
        }
        if key == 'n' {
            v = View::default();
        }
        println!("{}", l.back);
        if io::stdin().read_line(&mut String::new())? == 0 {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_uses_half_blocks() -> Result<()> {
        let lines = logo_lines(r##"[["#ff0000",null],["#00ff00","#0000ff"]]"##)?;
        ensure!(lines.len() == 1);
        let spans = &lines[0].spans;
        ensure!(spans.len() == 2);
        ensure!(spans[0].content == "▀");
        ensure!(spans[0].style.fg == Some(Color::Rgb(255, 0, 0)));
        ensure!(spans[0].style.bg == Some(Color::Rgb(0, 255, 0)));
        ensure!(spans[1].content == "▄");
        ensure!(spans[1].style.fg == Some(Color::Rgb(0, 0, 255)));
        ensure!(spans[1].style.bg.is_none());
        Ok(())
    }

    #[test]
    fn logo_odd_rows_and_empty_pixels() -> Result<()> {
        let lines = logo_lines(r##"[[null,"#123456"],["#abcdef",null],["#010203",null]]"##)?;
        ensure!(lines.len() == 2);
        let first = &lines[0].spans;
        ensure!(first[0].content == "▄");
        ensure!(first[0].style.fg == Some(Color::Rgb(0xab, 0xcd, 0xef)));
        ensure!(first[1].content == "▀");
        ensure!(first[1].style.fg == Some(Color::Rgb(0x12, 0x34, 0x56)));
        let second = &lines[1].spans;
        ensure!(second[0].content == "▀");
        ensure!(second[0].style.fg == Some(Color::Rgb(1, 2, 3)));
        ensure!(second[1].content == " ");
        ensure!(second[1].style.fg.is_none());
        Ok(())
    }

    #[test]
    fn logo_rejects_invalid_shapes_and_colors() -> Result<()> {
        for bad in [
            "",
            "[]",
            "[[]]",
            r##"[["#000000"],[]]"##,
            r##"[["#fff"]]"##,
            r##"[["red"]]"##,
            r##"[["#12345g"]]"##,
            "[[1]]",
        ] {
            ensure!(logo_lines(bad).is_err(), "accepted invalid logo: {bad}");
        }
        let wide = format!("[{}]", vec![r##""#000000""##; 33].join(","));
        ensure!(logo_lines(&wide).is_err(), "accepted width > 32");
        let tall = format!("[{}]", vec![r##"["#000000"]"##; 17].join(","));
        ensure!(logo_lines(&tall).is_err(), "accepted height > 16");
        Ok(())
    }
}
