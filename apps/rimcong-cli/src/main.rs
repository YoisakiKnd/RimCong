mod args;
mod catalog;
mod instances;
mod output;
use anyhow::{Context, Result, ensure};
use args::*;
use clap::{CommandFactory, Parser};
use output::Output;
use rimcong_domain::InstanceConfig;
use rimcong_service::{self as svc, Session};
use serde_json::json;
use std::io::{self, IsTerminal};
use std::process::ExitCode;
#[derive(Debug)]
struct Usage;
#[derive(Debug)]
struct Conflict;
impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid arguments or instance")
    }
}
impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("configuration conflict")
    }
}
fn main() -> ExitCode {
    let json = std::env::args_os()
        .take_while(|v| v != "--")
        .any(|v| v == "--json");
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            if json && !e.use_stderr() {
                return ExitCode::from(Output::new(json!(e.to_string())).emit(true, true, false));
            }
            if json {
                println!("{}", json!({"error":e.to_string(),"exit_code":2}));
                return ExitCode::from(2);
            }
            e.exit()
        }
    };
    let o = &cli.options;
    match run(o, cli.command) {
        Ok(Some(out)) => ExitCode::from(out.emit(o.json, o.no_color, o.strict)),
        Ok(None) => ExitCode::SUCCESS,
        Err(e) => {
            let code = if e.is::<Usage>() {
                2
            } else if e.is::<Conflict>() {
                3
            } else {
                1
            };
            if o.json {
                println!("{}", json!({"error":format!("{e:#}"),"exit_code":code}))
            } else {
                eprintln!("rimcong · {e:#}")
            };
            ExitCode::from(code)
        }
    }
}
fn run(o: &Options, cmd: Action) -> Result<Option<Output>> {
    let out = match cmd {
        Action::Completions { shell } => {
            let mut bytes = Vec::new();
            clap_complete::generate(shell, &mut Cli::command(), "rimcong", &mut bytes);
            let script = String::from_utf8(bytes)?;
            if !o.json {
                print!("{script}");
                return Ok(None);
            }
            Output::new(json!(script))
        }
        Action::Doctor => instances::doctor(o)?,
        Action::Discover => instances::discover()?,
        Action::Instance(c) => instances::manage(o, c).context(Usage)?,
        Action::Extract { save: file } | Action::Save(Save::Extract { file }) => {
            Output::new(json!(svc::extract(&file)?))
        }
        Action::Tui { demo } => {
            if o.json || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err(
                    anyhow::anyhow!("tui requires an interactive terminal without --json")
                        .context(Usage),
                );
            }
            let instance = if demo {
                None
            } else {
                Some(o.resolve(None).context(Usage)?)
            };
            rimcong_tui::run(instance, o.no_color, o.strict)?;
            return Ok(None);
        }
        rest => {
            let i = o.resolve(None).context(Usage)?;
            match rest {
                Action::Launch { dry_run, args } => {
                    let c = svc::launch(&i, &args)?;
                    let mut data = json!({
                        "program": c.get_program().to_string_lossy(),
                        "args": c.get_args().map(|v|v.to_string_lossy()).collect::<Vec<_>>(),
                        "cwd": c.get_current_dir(),
                        "dry_run": dry_run
                    });
                    if !dry_run {
                        let child = svc::spawn(&i, &args)?;
                        data["pid"] = json!(child.id());
                    }
                    Output::new(data)
                }
                Action::Backup(Backup::List) => Output::new(json!(svc::backups(&i)?)),
                Action::Backup(Backup::Restore { id, yes }) => {
                    if !yes {
                        if o.json || !io::stdin().is_terminal() {
                            return Err(anyhow::anyhow!("restore requires --yes").context(Usage));
                        }
                        eprintln!("Restore {id} to {}? [y/N]", i.config.display());
                        let mut answer = String::new();
                        io::stdin().read_line(&mut answer)?;
                        ensure!(answer.trim().eq_ignore_ascii_case("y"), "cancelled");
                    }
                    svc::restore(&i, &id).context(Conflict)?;
                    Output::new(json!({"restored":id}))
                }
                Action::Rules(c) => {
                    use svc::RuleChange::*;
                    let edit = |a: &str, b: &str, change| {
                        svc::edit_rule(&i, &catalog::id(a)?, &catalog::id(b)?, change)
                    };
                    match c {
                        Rules::List => {}
                        Rules::AddBefore { a, b } => edit(&a, &b, Before)?,
                        Rules::AddAfter { a, b } => edit(&a, &b, After)?,
                        Rules::Remove { a, b } => edit(&a, &b, Remove)?,
                        Rules::ImportRimsort { dir } => {
                            return Ok(Some(Output::new(json!(svc::import_rules(&i, &dir)?))));
                        }
                    }
                    Output::new(svc::read_rules(&i)?)
                }
                other => catalog::execute(i, other, o.strict)?,
            }
        }
    };
    Ok(Some(out))
}
