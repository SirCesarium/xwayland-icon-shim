use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "List XWayland windows")]
    List,

    #[command(about = "Watch new windows and keep their entries current")]
    Run,

    #[command(about = "Generate desktop entries for open windows")]
    Sync,
}
