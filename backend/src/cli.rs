use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;

#[derive(Parser)]
#[command(name = "aerostatus", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Open the interactive CLI menu (does not start the server)
    Cli,
    /// Run pending database migrations
    Migrate,
    /// Create an admin account for the /manage panel (or reset an existing one's password)
    CreateAdmin {
        #[arg(long)]
        username: String,
    },
    /// Make the database password and keys once, for the init container
    InitSecrets {
        /// Where to write them (default /secrets, or SECRETS_DIR)
        #[arg(long)]
        dir: Option<std::path::PathBuf>,
    },
}

pub fn print_version() {
    println!(
        "  {} {}",
        "AeroStatus — self-hosted monitoring".bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );
    println!();
}
