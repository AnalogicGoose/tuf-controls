use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{Parser, Subcommand};
use tuf_controls_core::error::HardwareError;
use tuf_controls_core::gpu::{GpuChangeOutcome, GpuMode, MuxMode};
use tuf_controls_core::keyboard::{RgbColor, RgbMode, RgbSpeed};
use tuf_controls_core::profile::PerformanceProfile;
use tuf_controls_core::update::{self, InstallOutcome, UpdateStatus};
use tuf_controls_core::{battery, gpu, keyboard, power, profile, sensors};

const AFTER_HELP: &str = "\
Examples:
  tuf-controls                         Show live hardware status
  tuf-controls tui                     Launch interactive terminal UI
  tuf-controls gui                     Launch desktop GUI + system tray
  tuf-controls profile turbo           Switch performance profile
  tuf-controls battery 80              Cap battery charge at 80%
  tuf-controls gpu eco                 Switch to iGPU-only Eco mode
  tuf-controls mux dgpu --reboot       Switch MUX to dGPU and reboot
  tuf-controls kbd brightness 2        Set keyboard brightness to Medium
  tuf-controls kbd rgb static \"#ffaa00\" Set TUF RGB effect and color
  tuf-controls update                  Check GitHub for a new release and update";

fn cli_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::Yellow.on_default() | Effects::BOLD)
        .usage(AnsiColor::Yellow.on_default() | Effects::BOLD)
        .literal(AnsiColor::Cyan.on_default() | Effects::BOLD)
        .placeholder(AnsiColor::BrightBlack.on_default())
        .valid(AnsiColor::Green.on_default() | Effects::BOLD)
        .invalid(AnsiColor::Red.on_default() | Effects::BOLD)
        .error(AnsiColor::Red.on_default() | Effects::BOLD)
}

#[derive(Parser)]
#[command(
    name = "tuf-controls",
    version,
    about = "Minimalistic Linux control tool for ASUS Laptops",
    styles = cli_styles(),
    help_template = "{name} {version} — {about-with-newline}\n{usage-heading} {usage}\n\n{all-args}{after-help}",
    after_help = AFTER_HELP
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Show live hardware status (default when no subcommand is given)
    Status,

    /// Launch the interactive terminal dashboard (TUI)
    Tui,

    /// Launch the cross-DE desktop GUI & system tray
    Gui {
        /// Start hidden in the system tray when a tray host is available
        #[arg(long)]
        minimized: bool,

        /// Disable the StatusNotifierItem system tray and run as a standalone window
        #[arg(long)]
        no_tray: bool,
    },

    /// Get or set performance profile (silent, balanced, turbo)
    Profile {
        #[arg(value_name = "SILENT|BALANCED|TURBO")]
        target: Option<String>,
    },

    /// Get battery status or set charge limit (60-100)
    Battery {
        #[arg(value_name = "60-100")]
        limit: Option<u8>,
    },

    /// Get or switch hardware GPU MUX (hybrid, dgpu)
    Mux {
        #[arg(value_name = "HYBRID|DGPU")]
        target: Option<String>,

        /// Reboot immediately if the switch requires a reboot
        #[arg(long)]
        reboot: bool,
    },

    /// Get or switch GPU mode via supergfxctl (eco, standard, ultimate)
    Gpu {
        #[arg(value_name = "ECO|STANDARD|ULTIMATE")]
        target: Option<String>,

        /// Reboot immediately if the switch requires a reboot
        #[arg(long)]
        reboot: bool,
    },

    /// Get or set keyboard backlight brightness and TUF RGB
    Kbd {
        #[command(subcommand)]
        action: Option<KbdAction>,
    },

    /// Reboot the system cleanly via systemd-logind / elogind
    Reboot {
        /// Skip the [y/N] confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },

    /// Check GitHub Releases for a newer version and optionally install it
    Update {
        /// Check for updates without downloading or installing
        #[arg(long)]
        check: bool,

        /// Skip the [y/N] confirmation prompt
        #[arg(short, long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum KbdAction {
    /// Set keyboard backlight brightness (0-3)
    Brightness {
        #[arg(value_name = "0-3")]
        level: u8,
    },

    /// Set TUF RGB effect and hex color (e.g. `kbd rgb static "#ff5500"`)
    Rgb {
        #[arg(value_name = "MODE")]
        mode: String,
        #[arg(value_name = "#RRGGBB")]
        color: String,
        #[arg(long, default_value = "medium", value_name = "SLOW|MEDIUM|FAST")]
        speed: String,

        /// Apply temporarily without saving to EC across reboots
        #[arg(long)]
        no_save: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), HardwareError> {
    match cli.command.unwrap_or(Commands::Status) {
        Commands::Status => {
            print_status();
            Ok(())
        }

        Commands::Tui => tuf_controls_tui::run(),

        Commands::Gui { minimized, no_tray } => {
            tuf_controls_gui::run(tuf_controls_gui::GuiOptions {
                start_minimized: minimized,
                enable_tray: !no_tray,
            })
        }

        Commands::Profile { target: None } => {
            let current = profile::read_current()?;
            println!("Performance Profile: {current}");
            Ok(())
        }

        Commands::Profile { target: Some(name) } => {
            let target = PerformanceProfile::from_user_input(&name)?;
            profile::set_current(target)?;
            println!("Performance Profile set to {target}.");
            Ok(())
        }

        Commands::Battery { limit: None } => {
            let bat = battery::read_info()?;
            let limit = match bat.charge_limit_percent {
                Some(pct) => format!("{pct}%"),
                None => "unsupported".to_string(),
            };
            println!(
                "Battery ({}): {}% ({}, limit: {})",
                bat.name, bat.capacity_percent, bat.status, limit
            );
            Ok(())
        }

        Commands::Battery { limit: Some(pct) } => {
            battery::set_charge_limit(pct)?;
            println!("Battery charge limit set to {pct}%.");
            Ok(())
        }

        Commands::Mux {
            target: None,
            reboot: _,
        } => {
            let g = gpu::read_status()?;
            let mux_str = match g.mux {
                Some(m) => m.to_string(),
                None => "None".to_string(),
            };
            println!("GPU MUX        : {mux_str}");
            println!(
                "Pending Reboot : {}",
                if g.pending_reboot { "Yes" } else { "No" }
            );
            Ok(())
        }

        Commands::Mux {
            target: Some(name),
            reboot,
        } => {
            let target = MuxMode::from_user_input(&name)?;
            let outcome = gpu::set_mux(target)?;
            handle_gpu_outcome(&format!("GPU MUX -> {target}"), outcome, reboot)
        }

        Commands::Gpu {
            target: None,
            reboot: _,
        } => {
            let g = gpu::read_status()?;
            let mux_str = match g.mux {
                Some(m) => m.to_string(),
                None => "None".to_string(),
            };
            println!(
                "GPU Mode : {} (MUX: {}, dGPU: {})",
                g.mode, mux_str, g.dgpu_power
            );
            Ok(())
        }

        Commands::Gpu {
            target: Some(name),
            reboot,
        } => {
            let target = GpuMode::from_user_input(&name)?;
            let outcome = gpu::set_mode(target)?;
            handle_gpu_outcome(&format!("GPU Mode -> {target}"), outcome, reboot)
        }

        Commands::Kbd { action: None } => {
            let kbd = keyboard::read_status()?;
            let rgb = match (kbd.supports_tuf_rgb, kbd.active_rgb) {
                (true, Some(state)) => format!("TUF RGB: {state}"),
                (true, None) => "TUF RGB".to_string(),
                (false, _) => "single-color".to_string(),
            };
            println!(
                "Keyboard Backlight: {}/{} ({}, {})",
                kbd.brightness,
                kbd.max_brightness,
                kbd.level_label(),
                rgb
            );
            Ok(())
        }

        Commands::Kbd {
            action: Some(KbdAction::Brightness { level }),
        } => {
            keyboard::set_brightness(level)?;
            println!("Keyboard brightness set to {level}.");
            Ok(())
        }

        Commands::Kbd {
            action:
                Some(KbdAction::Rgb {
                    mode,
                    color,
                    speed,
                    no_save,
                }),
        } => {
            let mode = RgbMode::from_user_input(&mode)?;
            let color = RgbColor::from_hex(&color)?;
            let speed = RgbSpeed::from_user_input(&speed)?;
            keyboard::set_rgb(mode, color, speed, !no_save)?;
            println!("Keyboard RGB updated.");
            Ok(())
        }

        Commands::Reboot { yes } => {
            if yes || prompt_yes_no("Reboot the system now? [y/N]: ") {
                println!("Rebooting...");
                power::reboot()?;
            } else {
                println!("Reboot cancelled.");
            }
            Ok(())
        }

        Commands::Update { check, yes } => handle_update(check, yes),
    }
}

fn handle_update(check_only: bool, auto_yes: bool) -> Result<(), HardwareError> {
    println!("Checking GitHub Releases ({})...", update::GITHUB_REPO);
    match update::check_for_update()? {
        UpdateStatus::UpToDate {
            current,
            latest: None,
        } => {
            println!("tuf-controls v{current} is up to date (no GitHub releases published yet).");
            Ok(())
        }
        UpdateStatus::UpToDate {
            current,
            latest: Some(latest),
        } => {
            println!("tuf-controls v{current} is up to date (latest: v{latest}).");
            Ok(())
        }
        UpdateStatus::UpdateAvailable { current, release } => {
            println!(
                "Update available: v{current} -> v{} ({})",
                release.version, release.html_url
            );
            if !release.notes.is_empty() {
                println!("\nRelease notes:\n{}", release.notes);
            }
            if check_only {
                return Ok(());
            }

            let prompt = format!("Download and install v{} now? [y/N]: ", release.version);
            if !auto_yes && !prompt_yes_no(&prompt) {
                println!("Update cancelled.");
                return Ok(());
            }

            println!("Downloading and verifying v{}...", release.version);
            match update::install_release(&release)? {
                InstallOutcome::Installed {
                    version,
                    updated_binaries,
                } => {
                    println!("Updated to v{version}!");
                    for path in updated_binaries {
                        println!("  - {}", path.display());
                    }
                    Ok(())
                }
                InstallOutcome::ManualRequired {
                    version,
                    release_url,
                    reason,
                } => {
                    println!("Manual update required for v{version}: {reason}");
                    println!("Download from: {release_url}");
                    Ok(())
                }
            }
        }
    }
}

fn handle_gpu_outcome(
    label: &str,
    outcome: GpuChangeOutcome,
    auto_reboot: bool,
) -> Result<(), HardwareError> {
    match outcome {
        GpuChangeOutcome::AlreadyActive => {
            println!("{label}: already active, nothing to do.");
        }
        GpuChangeOutcome::CancelledPending => {
            println!("{label}: pending change cancelled (nothing will change on reboot).");
            println!("Note: ASUS firmware keeps pending_reboot=1 until reboot; that is normal.");
        }
        GpuChangeOutcome::Applied => {
            println!("{label}: applied.");
        }
        GpuChangeOutcome::LogoutRequired => {
            println!("{label}: accepted — log out and back in to complete the switch.");
        }
        GpuChangeOutcome::RebootRequired => {
            println!("{label}: accepted — reboot required to apply.");
            println!(
                "Tip: if display backlight stops responding after a MUX switch, reset the EC \
                 (power off -> unplug charger -> hold power button 40s)."
            );

            if auto_reboot {
                println!("Rebooting now (--reboot)...");
                power::reboot()?;
            } else if io::stdin().is_terminal() && prompt_yes_no("Reboot now? [y/N]: ") {
                println!("Rebooting...");
                power::reboot()?;
            }
        }
    }
    Ok(())
}

fn prompt_yes_no(prompt: &str) -> bool {
    if !io::stdin().is_terminal() {
        return false;
    }

    print!("{prompt}");
    let _ = io::stdout().flush();

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }

    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn print_status() {
    println!(
        "=== {} v{} ===",
        env!("CARGO_BIN_NAME").replace('-', " "),
        env!("CARGO_PKG_VERSION")
    );

    match profile::read_current() {
        Ok(p) => println!("Performance Profile : {p}"),
        Err(err) => println!("Performance Profile : unavailable ({err})"),
    }

    match battery::read_info() {
        Ok(bat) => {
            let limit = match bat.charge_limit_percent {
                Some(pct) => format!("{pct}%"),
                None => "unavailable".into(),
            };
            println!(
                "Battery ({:<4})      : {}% ({}, limit: {})",
                bat.name, bat.capacity_percent, bat.status, limit
            );
        }
        Err(err) => println!("Battery Info        : unavailable ({err})"),
    }

    let dgpu_power = match gpu::read_status() {
        Ok(g) => {
            let mux_str = match g.mux {
                Some(m) => m.to_string(),
                None => "None".to_string(),
            };
            println!(
                "GPU Mode            : {} (MUX: {}, dGPU: {})",
                g.mode, mux_str, g.dgpu_power
            );
            if g.pending_reboot {
                println!("Pending Reboot      : Yes (reboot to apply firmware change)");
            }
            g.dgpu_power
        }
        Err(err) => {
            println!("GPU Mode            : unavailable ({err})");
            gpu::read_dgpu_power_in(Path::new(gpu::PCI_DEVICES_DIR))
        }
    };

    let snap = sensors::read_snapshot(&dgpu_power);

    match snap.cpu_temp_c {
        Some(t) => println!("CPU Temp            : {t:.1} °C"),
        None => println!("CPU Temp            : unavailable"),
    }

    match snap.gpu_temp_c {
        Some(t) => println!("GPU Temp            : {t:.1} °C"),
        None => println!("GPU Temp            : {dgpu_power}"),
    }

    match snap.cpu_fan_rpm {
        Some(rpm) => println!("CPU Fan             : {rpm} RPM"),
        None => println!("CPU Fan             : unavailable"),
    }

    match snap.gpu_fan_rpm {
        Some(rpm) => println!("GPU Fan             : {rpm} RPM"),
        None => println!("GPU Fan             : unavailable"),
    }

    match keyboard::read_status() {
        Ok(kbd) => {
            let rgb = match (kbd.supports_tuf_rgb, kbd.active_rgb) {
                (true, Some(state)) => format!("TUF RGB: {state}"),
                (true, None) => "TUF RGB".to_string(),
                (false, _) => "single-color".to_string(),
            };
            println!(
                "Keyboard Backlight  : {}/{} ({}, {})",
                kbd.brightness,
                kbd.max_brightness,
                kbd.level_label(),
                rgb
            );
        }
        Err(err) => println!("Keyboard Backlight  : unavailable ({err})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn verify_cli_definition() {
        Cli::command().debug_assert();
    }
}
