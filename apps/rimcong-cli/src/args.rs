use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
#[derive(Parser)]
#[command(
    name = "rimcong",
    version,
    about = "RimWorld mod manager · pass --write to commit active-list edits"
)]
pub struct Cli {
    #[command(flatten)]
    pub options: Options,
    #[command(subcommand)]
    pub command: Action,
}
#[derive(Args)]
pub struct Options {
    #[arg(long, global = true)]
    pub json: bool,
    #[arg(long, global = true)]
    pub no_color: bool,
    #[arg(long, global = true)]
    pub strict: bool,
    #[arg(long, global = true)]
    pub instance: Option<String>,
    #[arg(long, global = true)]
    pub root: Option<PathBuf>,
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    #[arg(long, global = true)]
    pub workshop: Option<PathBuf>,
    #[arg(long, global = true)]
    pub savedatafolder: Option<PathBuf>,
    #[arg(long, global = true, value_enum)]
    pub launcher: Option<Mode>,
    /// Repeat for each argv element, e.g. --wrapper gamemoderun --wrapper mangohud.
    #[arg(long, global = true)]
    pub wrapper: Vec<String>,
}
#[derive(ValueEnum, Clone, Copy)]
pub enum Mode {
    Direct,
    Steam,
    Flatpak,
}
#[derive(Args)]
pub struct WriteOptions {
    #[arg(long, conflicts_with = "dry_run")]
    pub write: bool,
    #[arg(long)]
    pub dry_run: bool,
}
#[derive(Subcommand)]
pub enum Action {
    /// Check installation, paths, config, permissions and external tools.
    Doctor,
    Discover,
    #[command(subcommand)]
    Instance(Instance),
    #[command(subcommand)]
    Mods(Mods),
    Sort {
        #[command(flatten)]
        apply: WriteOptions,
        #[arg(long)]
        explain: bool,
    },
    #[command(subcommand)]
    Rules(Rules),
    #[command(subcommand)]
    Profile(ProfileCmd),
    #[command(subcommand)]
    Save(Save),
    #[command(subcommand)]
    Backup(Backup),
    Launch {
        #[arg(long)]
        dry_run: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    Tui {
        #[arg(long)]
        demo: bool,
    },
    Completions {
        shell: clap_complete::Shell,
    },
    Extract {
        save: PathBuf,
    },
    Scan {
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        sort: bool,
        #[arg(long, requires = "sort")]
        write: bool,
        #[arg(long)]
        profile: Option<String>,
    },
}
#[derive(Subcommand)]
pub enum Instance {
    Discover,
    List,
    Add {
        name: String,
        #[arg(long)]
        from: Option<usize>,
        #[arg(long)]
        default: bool,
    },
    Use {
        name: String,
    },
    Show {
        name: Option<String>,
    },
    Remove {
        name: String,
    },
}
#[derive(Subcommand)]
pub enum Mods {
    List {
        #[arg(long, conflicts_with = "inactive")]
        active: bool,
        #[arg(long)]
        inactive: bool,
        #[arg(long, conflicts_with_all = ["active", "inactive"])]
        warnings: bool,
    },
    Search {
        query: String,
    },
    Info {
        id: String,
    },
    Tree {
        id: String,
    },
    Enable {
        #[arg(required = true)]
        ids: Vec<String>,
        #[command(flatten)]
        apply: WriteOptions,
    },
    Disable {
        #[arg(required = true)]
        ids: Vec<String>,
        #[command(flatten)]
        apply: WriteOptions,
    },
    Move {
        id: String,
        #[arg(long,conflicts_with_all=["index","after"],required_unless_present_any=["index","after"])]
        before: Option<String>,
        #[arg(long, conflicts_with = "index")]
        after: Option<String>,
        /// New position starting at 1.
        #[arg(long)]
        index: Option<usize>,
        #[command(flatten)]
        apply: WriteOptions,
    },
}
#[derive(Subcommand)]
pub enum Rules {
    List,
    AddBefore { a: String, b: String },
    AddAfter { a: String, b: String },
    Remove { a: String, b: String },
    ImportRimsort { dir: PathBuf },
}
#[derive(Subcommand)]
pub enum ProfileCmd {
    List,
    Save {
        name: String,
    },
    Apply {
        name: String,
        #[command(flatten)]
        apply: WriteOptions,
    },
    Diff {
        a: String,
        b: Option<String>,
    },
    Export {
        name: String,
        path: PathBuf,
    },
    Import {
        name: String,
        path: PathBuf,
    },
    Delete {
        name: String,
    },
}
#[derive(Subcommand)]
pub enum Save {
    Extract {
        file: PathBuf,
    },
    Compare {
        file: PathBuf,
    },
    Apply {
        file: PathBuf,
        #[command(flatten)]
        apply: WriteOptions,
    },
}
#[derive(Subcommand)]
pub enum Backup {
    List,
    Restore {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}
