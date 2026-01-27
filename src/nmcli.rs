use std::process::{Command, Output};
use std::time::Duration;

use crate::error::{WifiError, WifiResult};
use crate::types::{NetworkInfo, SecurityType};
use log::{debug, trace};

/// Split an nmcli terse-mode line on unescaped colons.
///
/// nmcli's terse mode (-t) uses colons as field separators but escapes literal
/// colons within values as `\:`. This function properly handles the escaping.
fn split_nmcli_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\\' {
            // Check next character for escape sequence
            if let Some(&next) = chars.peek() {
                if next == ':' || next == '\\' {
                    // Escaped colon or backslash - consume and add literal
                    chars.next();
                    current.push(next);
                } else {
                    // Not an escape sequence, keep the backslash
                    current.push(c);
                }
            } else {
                // Backslash at end of string
                current.push(c);
            }
        } else if c == ':' {
            // Unescaped colon - field separator
            fields.push(current);
            current = String::new();
        } else {
            current.push(c);
        }
    }

    // Don't forget the last field
    fields.push(current);

    fields
}

/// Low-level wrapper around nmcli commands
pub(crate) struct NmCli {
    /// The wireless interface to operate on
    interface: String,
}

impl NmCli {
    /// Create a new NmCli instance for the given interface
    pub fn new(interface: impl Into<String>) -> Self {
        Self {
            interface: interface.into(),
        }
    }

    /// Get the interface name
    pub fn interface(&self) -> &str {
        &self.interface
    }

    /// Execute an nmcli command and return the output
    fn execute(&self, args: &[&str]) -> WifiResult<Output> {
        debug!("Executing: nmcli {}", args.join(" "));

        let output = Command::new("nmcli").args(args).output()?;

        trace!(
            "nmcli stdout: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        trace!(
            "nmcli stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        Ok(output)
    }

    /// Execute nmcli and expect success, returning stdout as string
    fn execute_success(&self, args: &[&str]) -> WifiResult<String> {
        let output = self.execute(args)?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Err(WifiError::NmcliError { message: stderr })
        }
    }

    /// Check if the wireless interface exists
    pub fn interface_exists(&self) -> WifiResult<bool> {
        let output = self.execute(&["device", "status"])?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout.lines().any(|line| line.starts_with(&self.interface)))
    }

    /// Check if WiFi is enabled
    pub fn is_wifi_enabled(&self) -> WifiResult<bool> {
        let output = self.execute_success(&["radio", "wifi"])?;
        Ok(output.trim() == "enabled")
    }

    /// Enable WiFi radio
    pub fn enable_wifi(&self) -> WifiResult<()> {
        self.execute_success(&["radio", "wifi", "on"])?;
        Ok(())
    }

    /// Disable WiFi radio
    pub fn disable_wifi(&self) -> WifiResult<()> {
        self.execute_success(&["radio", "wifi", "off"])?;
        Ok(())
    }

    /// Get the current connection name for the interface (if any)
    pub fn get_active_connection(&self) -> WifiResult<Option<String>> {
        let output = self.execute_success(&[
            "-t",
            "-f",
            "DEVICE,CONNECTION",
            "device",
            "status",
        ])?;

        for line in output.lines() {
            let parts = split_nmcli_fields(line);
            if parts.len() >= 2 && parts[0] == self.interface {
                let conn = parts[1].trim();
                if conn.is_empty() || conn == "--" {
                    return Ok(None);
                }
                return Ok(Some(conn.to_string()));
            }
        }

        Ok(None)
    }

    /// Check if the current connection is a hotspot
    pub fn is_hotspot_active(&self) -> WifiResult<bool> {
        if let Some(conn_name) = self.get_active_connection()? {
            let output = self.execute_success(&[
                "-t",
                "-f",
                "connection.type,802-11-wireless.mode",
                "connection",
                "show",
                &conn_name,
            ])?;

            for line in output.lines() {
                if line.contains("802-11-wireless.mode") && line.contains("ap") {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Scan for available WiFi networks
    pub fn scan_networks(&self) -> WifiResult<Vec<NetworkInfo>> {
        // Trigger a rescan
        let _ = self.execute(&["device", "wifi", "rescan", "ifname", &self.interface]);

        // Small delay to allow scan to complete
        std::thread::sleep(Duration::from_millis(500));

        // Get the list of networks
        let output = self.execute_success(&[
            "-t",
            "-f",
            "IN-USE,BSSID,SSID,SIGNAL,SECURITY,FREQ",
            "device",
            "wifi",
            "list",
            "ifname",
            &self.interface,
        ])?;

        let mut networks = Vec::new();
        for line in output.lines() {
            if line.is_empty() {
                continue;
            }

            let parts = split_nmcli_fields(line);
            if parts.len() >= 5 {
                let in_use = parts[0].trim() == "*";
                let bssid = parts[1].trim();
                let ssid = parts[2].trim();
                let signal: u8 = parts[3].trim().parse().unwrap_or(0);
                let security = SecurityType::from(parts[4].trim());
                let freq: Option<u32> = parts.get(5).and_then(|f| {
                    f.split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                });

                if !ssid.is_empty() {
                    let mut network = NetworkInfo::new(ssid, signal, security)
                        .with_connected(in_use);

                    if !bssid.is_empty() && bssid != "--" {
                        network = network.with_bssid(bssid);
                    }

                    if let Some(f) = freq {
                        network = network.with_frequency(f);
                    }

                    networks.push(network);
                }
            }
        }

        // Sort by signal strength (descending)
        networks.sort_by(|a, b| b.signal_strength.cmp(&a.signal_strength));

        Ok(networks)
    }

    /// Connect to a WiFi network
    pub fn connect(&self, ssid: &str, password: Option<&str>) -> WifiResult<()> {
        // First, check if a connection profile already exists
        let existing = self.connection_exists(ssid)?;

        if existing {
            // Try to activate existing connection
            debug!("Activating existing connection: {}", ssid);
            let result = self.execute(&["connection", "up", ssid, "ifname", &self.interface]);

            if let Ok(output) = result {
                if output.status.success() {
                    return Ok(());
                }
            }

            // If activation failed, delete and recreate
            debug!("Deleting stale connection: {}", ssid);
            let _ = self.execute(&["connection", "delete", ssid]);
        }

        // Create new connection
        let mut args = vec![
            "device",
            "wifi",
            "connect",
            ssid,
            "ifname",
            &self.interface,
        ];

        if let Some(pwd) = password {
            args.push("password");
            args.push(pwd);
        }

        let output = self.execute(&args)?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Err(WifiError::ConnectionFailed {
                ssid: ssid.to_string(),
                reason: stderr,
            })
        }
    }

    /// Check if a connection profile exists
    pub fn connection_exists(&self, name: &str) -> WifiResult<bool> {
        let output = self.execute_success(&["-t", "-f", "NAME", "connection", "show"])?;
        Ok(output.lines().any(|line| line.trim() == name))
    }

    /// Delete a connection profile
    pub fn delete_connection(&self, name: &str) -> WifiResult<()> {
        if self.connection_exists(name)? {
            self.execute_success(&["connection", "delete", name])?;
        }
        Ok(())
    }

    /// Disconnect the interface
    pub fn disconnect(&self) -> WifiResult<()> {
        let _ = self.execute(&["device", "disconnect", &self.interface]);
        Ok(())
    }

    /// Create and activate a hotspot
    pub fn create_hotspot(
        &self,
        ssid: &str,
        password: Option<&str>,
        band: &str,
        channel: u8,
    ) -> WifiResult<()> {
        // Delete any existing hotspot connection with same name
        let hotspot_name = format!("Hotspot-{}", ssid);
        let _ = self.delete_connection(&hotspot_name);

        let mut args = vec![
            "device",
            "wifi",
            "hotspot",
            "ifname",
            &self.interface,
            "ssid",
            ssid,
            "band",
            band,
        ];

        let channel_str = channel.to_string();
        if channel > 0 {
            args.push("channel");
            args.push(&channel_str);
        }

        if let Some(pwd) = password {
            if pwd.len() < 8 {
                return Err(WifiError::InvalidConfiguration(
                    "Hotspot password must be at least 8 characters".to_string(),
                ));
            }
            args.push("password");
            args.push(pwd);
        }

        let output = self.execute(&args)?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Err(WifiError::HotspotCreationFailed(stderr))
        }
    }

    /// Stop the hotspot
    pub fn stop_hotspot(&self) -> WifiResult<()> {
        // Get active connection
        if let Some(conn_name) = self.get_active_connection()? {
            // Disconnect
            self.disconnect()?;

            // Delete the hotspot connection profile if it looks like a hotspot
            if conn_name.starts_with("Hotspot") {
                let _ = self.delete_connection(&conn_name);
            }
        }
        Ok(())
    }

    /// Get IP address for the interface
    pub fn get_ip_address(&self) -> WifiResult<Option<String>> {
        let output = self.execute_success(&[
            "-t",
            "-f",
            "IP4.ADDRESS",
            "device",
            "show",
            &self.interface,
        ])?;

        for line in output.lines() {
            if line.starts_with("IP4.ADDRESS") {
                let parts = split_nmcli_fields(line);
                if parts.len() >= 2 {
                    let ip = parts[1].trim();
                    // Remove CIDR notation if present
                    let ip = ip.split('/').next().unwrap_or(ip);
                    if !ip.is_empty() {
                        return Ok(Some(ip.to_string()));
                    }
                }
            }
        }

        Ok(None)
    }

    /// Check internet connectivity by pinging a host
    pub fn check_connectivity(&self, target: &str, timeout_secs: u64) -> WifiResult<Option<u64>> {
        let timeout_str = timeout_secs.to_string();

        let output = Command::new("ping")
            .args(["-c", "1", "-W", &timeout_str, target])
            .output()?;

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            // Try to parse the latency from ping output
            // Format: "time=X.XX ms"
            for part in stdout.split_whitespace() {
                if part.starts_with("time=") {
                    if let Some(time_str) = part.strip_prefix("time=") {
                        if let Ok(ms) = time_str.parse::<f64>() {
                            return Ok(Some(ms as u64));
                        }
                    }
                }
            }
            // Connected but couldn't parse latency
            Ok(Some(0))
        } else {
            Ok(None)
        }
    }

    /// Check connectivity using NetworkManager's built-in check
    pub fn nm_connectivity_check(&self) -> WifiResult<bool> {
        let output = self.execute_success(&["networking", "connectivity", "check"])?;
        let status = output.trim().to_lowercase();
        Ok(status == "full" || status == "limited")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_security_type_parsing() {
        assert!(matches!(SecurityType::from(""), SecurityType::Open));
        assert!(matches!(SecurityType::from("--"), SecurityType::Open));
        assert!(matches!(SecurityType::from("WPA2"), SecurityType::Wpa2Psk));
        assert!(matches!(SecurityType::from("WPA3"), SecurityType::Wpa3Psk));
        assert!(matches!(SecurityType::from("WPA1 WPA2"), SecurityType::Wpa2Psk));
        assert!(matches!(SecurityType::from("WEP"), SecurityType::Wep));
    }

    #[test]
    fn test_split_nmcli_fields_simple() {
        let fields = split_nmcli_fields("field1:field2:field3");
        assert_eq!(fields, vec!["field1", "field2", "field3"]);
    }

    #[test]
    fn test_split_nmcli_fields_escaped_colon() {
        // BSSID with escaped colons: AA\:BB\:CC\:DD\:EE\:FF
        let fields = split_nmcli_fields("*:AA\\:BB\\:CC\\:DD\\:EE\\:FF:MySSID:85:WPA2");
        assert_eq!(fields, vec!["*", "AA:BB:CC:DD:EE:FF", "MySSID", "85", "WPA2"]);
    }

    #[test]
    fn test_split_nmcli_fields_escaped_backslash() {
        // Test escaped backslash: \\
        let fields = split_nmcli_fields("field1\\\\:field2");
        assert_eq!(fields, vec!["field1\\", "field2"]);
    }

    #[test]
    fn test_split_nmcli_fields_mixed() {
        // Mix of escaped colons and regular separators
        let fields = split_nmcli_fields(":AA\\:BB\\:CC\\:DD\\:EE\\:FF:Network\\:Name:90:WPA2:5180 MHz");
        assert_eq!(fields, vec!["", "AA:BB:CC:DD:EE:FF", "Network:Name", "90", "WPA2", "5180 MHz"]);
    }

    #[test]
    fn test_split_nmcli_fields_empty() {
        let fields = split_nmcli_fields("");
        assert_eq!(fields, vec![""]);
    }

    #[test]
    fn test_split_nmcli_fields_trailing_backslash() {
        let fields = split_nmcli_fields("field1\\");
        assert_eq!(fields, vec!["field1\\"]);
    }
}
