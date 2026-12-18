use std::process::ExitCode;

use clap::Parser;
use tuf_controls_gui::GuiOptions;

#[derive(Parser)]
#[command(
    name = "tuf-controls-gui",
    version,
    about = "Minimalistic Linux desktop GUI & tray for ASUS Laptops"
)]
struct Cli {
    /// Start hidden in the system tray when a tray host is available
    #[arg(long)]
    minimized: bool,

    /// Disable the StatusNotifierItem system tray and run as a standalone window
    #[arg(long)]
    no_tray: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let options = GuiOptions {
        start_minimized: cli.minimized,
        enable_tray: !cli.no_tray,
    };

    match tuf_controls_gui::run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}
