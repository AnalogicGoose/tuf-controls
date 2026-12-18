use std::path::Path;
use tuf_controls_core::{battery, gpu, keyboard, profile, sensors};

fn main() {
    println!("=== {} ===", env!("CARGO_BIN_NAME").replace("-", " "));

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
        Err(err) => println!("Battery Info : unavailable ({err})"),
    }

    let dgpu_power = match gpu::read_status() {
        Ok(g) => {
            println!(
                "GPU Mode            : {} (MUX: {}, dGPU: {})",
                g.mode, g.mux, g.dgpu_power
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
            let rgb = if kbd.supports_tuf_rgb {
                "TUF RGB"
            } else {
                "single-color"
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
