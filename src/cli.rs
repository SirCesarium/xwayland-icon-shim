#[derive(clap::Parser)]
#[command(version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(clap::Subcommand)]
pub enum Command {
    #[command(about = "List XWayland windows")]
    List,

    #[command(about = "Generate desktop entries for open windows")]
    Sync,
}
