pub mod app;
pub mod theme;
pub mod ui;

use std::io::{self, IsTerminal};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tuf_controls_core::error::HardwareError;
use tuf_controls_core::gpu::GpuMode;
use tuf_controls_core::profile::PerformanceProfile;
use tuf_controls_core::update::{self, InstallOutcome, ReleaseInfo, UpdateStatus};

use crate::app::{App, ToastKind};

/// Launch the interactive G-Helper × AnalogicGoose TUI.
pub fn run() -> Result<(), HardwareError> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(HardwareError::InvalidInput(
            "TUI requires an interactive terminal (TTY)".to_string(),
        ));
    }

    let mut terminal = ratatui::init();
    let result = run_loop(&mut terminal);
    ratatui::restore();
    result
}

enum UpdateBgEvent {
    Checked {
        manual: bool,
        result: Result<UpdateStatus, String>,
    },
    Installed(Result<InstallOutcome, String>),
}

fn spawn_update_check(tx: Sender<UpdateBgEvent>, manual: bool) {
    std::thread::spawn(move || {
        let result = update::check_for_update().map_err(|e| e.to_string());
        let _ = tx.send(UpdateBgEvent::Checked { manual, result });
    });
}

fn spawn_update_install(tx: Sender<UpdateBgEvent>, release: ReleaseInfo) {
    std::thread::spawn(move || {
        let result = update::install_release(&release).map_err(|e| e.to_string());
        let _ = tx.send(UpdateBgEvent::Installed(result));
    });
}

fn run_loop(terminal: &mut DefaultTerminal) -> Result<(), HardwareError> {
    let tick_rate = Duration::from_secs(1);
    let mut app = App::new();
    let mut last_tick = Instant::now();
    let (tx, rx) = mpsc::channel();
    spawn_update_check(tx.clone(), false);

    while !app.should_quit {
        while let Ok(bg) = rx.try_recv() {
            match bg {
                UpdateBgEvent::Checked { manual, result } => app.apply_update_check(manual, result),
                UpdateBgEvent::Installed(result) => app.apply_update_install(result),
            }
        }

        terminal
            .draw(|frame| ui::draw(frame, &app))
            .map_err(|err| HardwareError::CommandFailed {
                command: "tui draw".to_string(),
                message: err.to_string(),
            })?;

        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if event::poll(timeout).map_err(|err| HardwareError::CommandFailed {
            command: "tui event poll".to_string(),
            message: err.to_string(),
        })? && let Event::Key(key) =
            event::read().map_err(|err| HardwareError::CommandFailed {
                command: "tui event read".to_string(),
                message: err.to_string(),
            })?
            && key.kind == KeyEventKind::Press
        {
            handle_key(&mut app, key, &tx);
        }

        if last_tick.elapsed() >= tick_rate {
            app.refresh();
            last_tick = Instant::now();
        }
    }

    Ok(())
}

fn handle_key(app: &mut App, key: KeyEvent, tx: &Sender<UpdateBgEvent>) {
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        app.should_quit = true;
        return;
    }

    // Modal takes exclusive input so background hardware hotkeys can never fire accidentally.
    if app.confirm_reboot.is_some() {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => app.confirm_and_reboot(),
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => app.cancel_reboot(),
            _ => {}
        }
        return;
    }

    if let Some(release) = app.confirm_update.clone() {
        if app.update_in_progress {
            return;
        }
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.update_in_progress = true;
                spawn_update_install(tx.clone(), release);
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => app.cancel_update_modal(),
            _ => {}
        }
        return;
    }

    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Char('r') => {
            app.refresh();
            app.set_toast(ToastKind::Info, "Refreshed hardware telemetry");
        }
        KeyCode::Char('U') => {
            if let Some(release) = app.available_update.clone() {
                app.open_update_modal(release);
            } else {
                app.set_toast(ToastKind::Info, "Checking GitHub for updates...");
                spawn_update_check(tx.clone(), true);
            }
        }
        KeyCode::Char('1') => app.set_profile(PerformanceProfile::Silent),
        KeyCode::Char('2') => app.set_profile(PerformanceProfile::Balanced),
        KeyCode::Char('3') => app.set_profile(PerformanceProfile::Turbo),
        KeyCode::Char('e') => app.set_gpu_mode(GpuMode::Eco),
        KeyCode::Char('s') => app.set_gpu_mode(GpuMode::Standard),
        KeyCode::Char('u') => app.set_gpu_mode(GpuMode::Ultimate),
        KeyCode::Left | KeyCode::Char('-') => app.adjust_battery_limit(-5),
        KeyCode::Right | KeyCode::Char('+') | KeyCode::Char('=') => app.adjust_battery_limit(5),
        KeyCode::Char('[') => app.adjust_kbd_brightness(-1),
        KeyCode::Char(']') => app.adjust_kbd_brightness(1),
        KeyCode::Char('g') => app.cycle_rgb_preset(),
        KeyCode::Char('R') => app.request_reboot_modal("Manual reboot requested."),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_full_dashboard_and_modal_without_panicking() {
        let backend = TestBackend::new(100, 34);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();

        terminal.draw(|frame| ui::draw(frame, &app)).unwrap();

        app.request_reboot_modal("Test reboot modal");
        terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
    }

    #[test]
    fn handles_tiny_terminal_gracefully() {
        let backend = TestBackend::new(30, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        let app = App::new();

        terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
    }

    #[test]
    fn footer_never_clips_quit_label() {
        for (w, h) in [(78, 28), (54, 29)] {
            let backend = TestBackend::new(w, h);
            let mut terminal = Terminal::new(backend).unwrap();
            let app = App::new();

            terminal.draw(|frame| ui::draw(frame, &app)).unwrap();

            let buffer_text: String = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(
                buffer_text.contains("[q] Quit"),
                "expected '[q] Quit' in {w}x{h} terminal buffer"
            );
        }
    }
}
