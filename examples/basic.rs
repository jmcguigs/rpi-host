//! Basic example demonstrating WiFi management on Raspberry Pi 5
//!
//! This example shows how to:
//! - Scan for available networks
//! - Connect to a WiFi network
//! - Check internet connectivity
//! - Start a hotspot
//!
//! Run with: sudo cargo run --example basic

use rpi_host::{WifiManager, WifiMode};
use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    env_logger::init();

    // Create WiFi manager
    let wifi = WifiManager::new()?;
    println!("WiFi Manager initialized on interface: {}", wifi.interface());

    // Get current status
    let status = wifi.status()?;
    println!("\nCurrent Status:");
    println!("  Mode: {}", status.mode);
    println!("  Connection: {:?}", status.connection_name);
    println!("  IP Address: {:?}", status.ip_address);
    println!("  Has Internet: {}", status.has_internet);

    // Check command line arguments
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_usage(&args[0]);
        return Ok(());
    }

    match args[1].as_str() {
        "scan" => {
            println!("\nScanning for networks...");
            let networks = wifi.scan()?;
            println!("Found {} networks:\n", networks.len());

            for network in networks {
                let connected = if network.is_connected { " *" } else { "" };
                println!(
                    "  {:3}% | {:20} | {}{}",
                    network.signal_strength, network.ssid, network.security, connected
                );
            }
        }

        "connect" => {
            if args.len() < 3 {
                println!("Usage: {} connect <ssid> [password]", args[0]);
                return Ok(());
            }

            let ssid = &args[2];
            let password = args.get(3).map(|s| s.as_str());

            println!("Connecting to {}...", ssid);
            wifi.connect(ssid, password)?;
            println!("Connected!");

            // Check internet
            if wifi.has_internet()? {
                println!("Internet connectivity: OK");
            } else {
                println!("Internet connectivity: No internet access");
            }
        }

        "hotspot" => {
            if args.len() < 3 {
                println!("Usage: {} hotspot <ssid> [password]", args[0]);
                return Ok(());
            }

            let ssid = &args[2];
            let password = args.get(3).map(|s| s.as_str());

            println!("Starting hotspot '{}'...", ssid);
            wifi.start_hotspot(ssid, password)?;
            println!("Hotspot started!");

            let status = wifi.status()?;
            println!("IP Address: {:?}", status.ip_address);
        }

        "stop" => {
            let mode = wifi.get_mode()?;
            match mode {
                WifiMode::Hotspot => {
                    println!("Stopping hotspot...");
                    wifi.stop_hotspot()?;
                    println!("Hotspot stopped");
                }
                WifiMode::Client => {
                    println!("Disconnecting from network...");
                    wifi.disconnect()?;
                    println!("Disconnected");
                }
                WifiMode::Disconnected => {
                    println!("Already disconnected");
                }
            }
        }

        "status" => {
            let status = wifi.status()?;
            println!("\nDetailed Status:");
            println!("  Interface: {}", status.interface);
            println!("  Mode: {}", status.mode);
            println!("  Connection: {:?}", status.connection_name);
            println!("  IP Address: {:?}", status.ip_address);
            println!("  Has Internet: {}", status.has_internet);

            if status.mode == WifiMode::Client && status.has_internet {
                let connectivity = wifi.check_connectivity()?;
                println!("  Latency: {:?} ms", connectivity.latency_ms);
            }
        }

        _ => {
            print_usage(&args[0]);
        }
    }

    Ok(())
}

fn print_usage(program: &str) {
    println!(
        r#"
Usage: sudo {} <command> [args]

Commands:
  scan                    Scan for available WiFi networks
  connect <ssid> [pass]   Connect to a WiFi network
  hotspot <ssid> [pass]   Start a WiFi hotspot (password must be 8+ chars)
  stop                    Stop hotspot or disconnect from network
  status                  Show detailed connection status

Examples:
  sudo {} scan
  sudo {} connect MyNetwork mypassword
  sudo {} hotspot PiHotspot password123
  sudo {} stop
"#,
        program, program, program, program, program
    );
}
