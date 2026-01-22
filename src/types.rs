//! Types for WiFi management.
//!
//! This module contains all the data types used throughout the library:
//!
//! - [`WifiMode`]: Current operating mode (Client, Hotspot, Disconnected)
//! - [`NetworkInfo`]: Information about discovered WiFi networks
//! - [`HotspotConfig`]: Configuration builder for creating hotspots
//! - [`HotspotBand`]: WiFi frequency band selection
//! - [`SecurityType`]: Network security classification
//! - [`ConnectionStatus`]: Detailed connection status
//! - [`ConnectivityResult`]: Internet connectivity check results

/// The current operating mode of the WiFi interface.
///
/// # Example
///
/// ```no_run
/// use rpi_host::{WifiManager, WifiMode};
///
/// let wifi = WifiManager::new()?;
/// match wifi.get_mode()? {
///     WifiMode::Client => println!("Connected as client"),
///     WifiMode::Hotspot => println!("Running as hotspot"),
///     WifiMode::Disconnected => println!("Not connected"),
/// }
/// # Ok::<(), rpi_host::WifiError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiMode {
    /// WiFi is disabled or not connected to any network.
    Disconnected,
    /// Connected to a WiFi network as a client.
    Client,
    /// Operating as a WiFi hotspot (access point).
    Hotspot,
}

impl std::fmt::Display for WifiMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WifiMode::Disconnected => write!(f, "Disconnected"),
            WifiMode::Client => write!(f, "Client"),
            WifiMode::Hotspot => write!(f, "Hotspot"),
        }
    }
}

/// Security type of a WiFi network.
///
/// This enum represents the various WiFi security protocols that may be
/// encountered when scanning networks.
///
/// # Example
///
/// ```
/// use rpi_host::SecurityType;
///
/// let security = SecurityType::from("WPA2");
/// assert!(matches!(security, SecurityType::Wpa2Psk));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityType {
    /// Open network with no security. Anyone can connect.
    Open,
    /// WEP encryption. Legacy and insecure - avoid if possible.
    Wep,
    /// WPA Personal (PSK). Older but still common.
    WpaPsk,
    /// WPA2 Personal. Currently the most common security type.
    Wpa2Psk,
    /// WPA3 Personal. Newest and most secure.
    Wpa3Psk,
    /// WPA/WPA2/WPA3 Enterprise (802.1X). Requires username/password or certificate.
    Enterprise,
    /// Unknown or unrecognized security type.
    Unknown(String),
}

impl std::fmt::Display for SecurityType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SecurityType::Open => write!(f, "Open"),
            SecurityType::Wep => write!(f, "WEP"),
            SecurityType::WpaPsk => write!(f, "WPA-PSK"),
            SecurityType::Wpa2Psk => write!(f, "WPA2-PSK"),
            SecurityType::Wpa3Psk => write!(f, "WPA3-PSK"),
            SecurityType::Enterprise => write!(f, "Enterprise"),
            SecurityType::Unknown(s) => write!(f, "Unknown({})", s),
        }
    }
}

impl From<&str> for SecurityType {
    fn from(s: &str) -> Self {
        let lower = s.to_lowercase();
        if lower.is_empty() || lower == "--" {
            SecurityType::Open
        } else if lower.contains("wpa3") {
            SecurityType::Wpa3Psk
        } else if lower.contains("wpa2") {
            SecurityType::Wpa2Psk
        } else if lower.contains("wpa") {
            SecurityType::WpaPsk
        } else if lower.contains("wep") {
            SecurityType::Wep
        } else if lower.contains("802.1x") || lower.contains("enterprise") {
            SecurityType::Enterprise
        } else {
            SecurityType::Unknown(s.to_string())
        }
    }
}

/// Information about a discovered WiFi network.
///
/// Returned by [`WifiManager::scan()`][crate::WifiManager::scan] when scanning
/// for available networks.
///
/// # Example
///
/// ```no_run
/// use rpi_host::WifiManager;
///
/// let wifi = WifiManager::new()?;
/// for network in wifi.scan()? {
///     println!(
///         "{}: {}% signal, {} security{}",
///         network.ssid,
///         network.signal_strength,
///         network.security,
///         if network.is_connected { " (connected)" } else { "" }
///     );
/// }
/// # Ok::<(), rpi_host::WifiError>(())
/// ```
#[derive(Debug, Clone)]
pub struct NetworkInfo {
    /// The SSID (network name).
    pub ssid: String,

    /// Signal strength as a percentage (0-100).
    ///
    /// Higher values indicate a stronger signal.
    pub signal_strength: u8,

    /// Security type of the network.
    pub security: SecurityType,

    /// BSSID (MAC address of the access point).
    ///
    /// Useful for distinguishing between access points with the same SSID.
    pub bssid: Option<String>,

    /// Frequency in MHz (e.g., 2412 for channel 1, 5180 for channel 36).
    pub frequency: Option<u32>,

    /// Whether the device is currently connected to this network.
    pub is_connected: bool,
}

impl NetworkInfo {
    /// Create a new NetworkInfo with required fields.
    ///
    /// # Arguments
    ///
    /// * `ssid` - The network name
    /// * `signal_strength` - Signal strength (0-100)
    /// * `security` - Security type of the network
    pub fn new(ssid: impl Into<String>, signal_strength: u8, security: SecurityType) -> Self {
        Self {
            ssid: ssid.into(),
            signal_strength,
            security,
            bssid: None,
            frequency: None,
            is_connected: false,
        }
    }

    /// Set the BSSID (builder pattern).
    pub fn with_bssid(mut self, bssid: impl Into<String>) -> Self {
        self.bssid = Some(bssid.into());
        self
    }

    /// Set the frequency (builder pattern).
    pub fn with_frequency(mut self, frequency: u32) -> Self {
        self.frequency = Some(frequency);
        self
    }

    /// Set the connected status (builder pattern).
    pub fn with_connected(mut self, connected: bool) -> Self {
        self.is_connected = connected;
        self
    }
}

/// Configuration for creating a WiFi hotspot.
///
/// Use the builder pattern to configure hotspot settings before passing
/// to [`WifiManager::start_hotspot_with_config()`][crate::WifiManager::start_hotspot_with_config].
///
/// # Example
///
/// ```no_run
/// use rpi_host::{WifiManager, HotspotConfig, HotspotBand};
///
/// let wifi = WifiManager::new()?;
///
/// // Basic configuration
/// let config = HotspotConfig::new("MyHotspot")
///     .with_password("password123");
///
/// // Advanced configuration
/// let config = HotspotConfig::new("My5GHotspot")
///     .with_password("securepass")
///     .with_band(HotspotBand::A)
///     .with_channel(36);
///
/// wifi.start_hotspot_with_config(config)?;
/// # Ok::<(), rpi_host::WifiError>(())
/// ```
#[derive(Debug, Clone)]
pub struct HotspotConfig {
    /// The SSID (name) for the hotspot.
    pub ssid: String,

    /// Optional password for the hotspot.
    ///
    /// If `None`, creates an open network. If `Some`, must be at least 8 characters.
    pub password: Option<String>,

    /// The wireless interface to use.
    ///
    /// Defaults to "wlan0".
    pub interface: String,

    /// WiFi frequency band to use.
    ///
    /// Defaults to 2.4GHz ([`HotspotBand::Bg`]) for maximum compatibility.
    pub band: HotspotBand,

    /// WiFi channel to use.
    ///
    /// Set to 0 for automatic channel selection.
    pub channel: u8,
}

impl HotspotConfig {
    /// Create a new hotspot configuration with the given SSID.
    ///
    /// Uses default values:
    /// - No password (open network)
    /// - Interface: wlan0
    /// - Band: 2.4GHz
    /// - Channel: auto
    pub fn new(ssid: impl Into<String>) -> Self {
        Self {
            ssid: ssid.into(),
            password: None,
            interface: "wlan0".to_string(),
            band: HotspotBand::Bg,
            channel: 0,
        }
    }

    /// Set the hotspot password (must be at least 8 characters).
    pub fn with_password(mut self, password: impl Into<String>) -> Self {
        self.password = Some(password.into());
        self
    }

    /// Set the wireless interface to use.
    pub fn with_interface(mut self, interface: impl Into<String>) -> Self {
        self.interface = interface.into();
        self
    }

    /// Set the frequency band.
    ///
    /// Use [`HotspotBand::Bg`] (2.4GHz) for maximum device compatibility,
    /// or [`HotspotBand::A`] (5GHz) for faster speeds with compatible devices.
    pub fn with_band(mut self, band: HotspotBand) -> Self {
        self.band = band;
        self
    }

    /// Set the WiFi channel.
    ///
    /// For 2.4GHz, valid channels are typically 1-11 (varies by region).
    /// For 5GHz, common channels include 36, 40, 44, 48, 149, 153, 157, 161.
    /// Set to 0 for automatic selection.
    pub fn with_channel(mut self, channel: u8) -> Self {
        self.channel = channel;
        self
    }
}

/// WiFi frequency band for hotspot mode.
///
/// # Comparison
///
/// | Band | Frequency | Range | Speed | Compatibility |
/// |------|-----------|-------|-------|---------------|
/// | Bg   | 2.4 GHz   | Good  | Lower | Excellent     |
/// | A    | 5 GHz     | Lower | Higher| Good          |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HotspotBand {
    /// 2.4 GHz band (802.11b/g/n).
    ///
    /// Better range and wall penetration. Compatible with all WiFi devices.
    /// May experience more interference from other devices.
    #[default]
    Bg,

    /// 5 GHz band (802.11a/n/ac).
    ///
    /// Faster speeds and less interference, but shorter range.
    /// Not all devices support 5GHz.
    A,
}

impl std::fmt::Display for HotspotBand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HotspotBand::Bg => write!(f, "bg"),
            HotspotBand::A => write!(f, "a"),
        }
    }
}

/// Detailed status of the current WiFi connection.
///
/// Returned by [`WifiManager::status()`][crate::WifiManager::status].
///
/// # Example
///
/// ```no_run
/// use rpi_host::WifiManager;
///
/// let wifi = WifiManager::new()?;
/// let status = wifi.status()?;
///
/// println!("Interface: {}", status.interface);
/// println!("Mode: {}", status.mode);
/// println!("Connected to: {:?}", status.connection_name);
/// println!("IP: {:?}", status.ip_address);
/// println!("Internet: {}", status.has_internet);
/// # Ok::<(), rpi_host::WifiError>(())
/// ```
#[derive(Debug, Clone)]
pub struct ConnectionStatus {
    /// Current operating mode.
    pub mode: WifiMode,

    /// Name of the active connection.
    ///
    /// For client mode, this is the SSID. For hotspot mode, this is the hotspot name.
    /// `None` if disconnected.
    pub connection_name: Option<String>,

    /// IP address assigned to the interface.
    ///
    /// `None` if not connected or no IP assigned yet.
    pub ip_address: Option<String>,

    /// Whether internet is reachable.
    ///
    /// Only meaningful in client mode. Always `false` in hotspot mode.
    pub has_internet: bool,

    /// The wireless interface name (e.g., "wlan0").
    pub interface: String,
}

impl ConnectionStatus {
    /// Create a disconnected status for the given interface.
    pub fn disconnected(interface: impl Into<String>) -> Self {
        Self {
            mode: WifiMode::Disconnected,
            connection_name: None,
            ip_address: None,
            has_internet: false,
            interface: interface.into(),
        }
    }
}

/// Result of an internet connectivity check.
///
/// Returned by [`WifiManager::check_connectivity()`][crate::WifiManager::check_connectivity].
///
/// # Example
///
/// ```no_run
/// use rpi_host::WifiManager;
///
/// let wifi = WifiManager::new()?;
/// let result = wifi.check_connectivity()?;
///
/// if result.is_connected {
///     println!("Internet OK! Latency: {:?}ms to {}", result.latency_ms, result.target);
/// } else {
///     println!("No internet connection");
/// }
/// # Ok::<(), rpi_host::WifiError>(())
/// ```
#[derive(Debug, Clone)]
pub struct ConnectivityResult {
    /// Whether the connectivity check succeeded.
    pub is_connected: bool,

    /// Round-trip latency in milliseconds.
    ///
    /// `Some(ms)` if connected, `None` if not.
    pub latency_ms: Option<u64>,

    /// The target that was checked (IP address or hostname).
    pub target: String,
}
