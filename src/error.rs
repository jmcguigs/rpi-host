//! Error types for WiFi operations.
//!
//! This module provides the [`WifiError`] enum which represents all possible
//! errors that can occur when managing WiFi connections, and the [`WifiResult`]
//! type alias for convenience.
//!
//! # Example
//!
//! ```no_run
//! use rpi_host::{WifiManager, WifiError};
//!
//! fn connect_to_network() -> Result<(), WifiError> {
//!     let wifi = WifiManager::new()?;
//!
//!     match wifi.connect("MyNetwork", Some("password")) {
//!         Ok(()) => println!("Connected!"),
//!         Err(WifiError::ConnectionFailed { ssid, reason }) => {
//!             println!("Failed to connect to {}: {}", ssid, reason);
//!         }
//!         Err(e) => return Err(e),
//!     }
//!
//!     Ok(())
//! }
//! ```

use std::io;
use thiserror::Error;

/// Errors that can occur when managing WiFi connections.
///
/// This enum covers all error conditions that may arise during WiFi operations,
/// from command execution failures to connectivity issues.
///
/// # Error Categories
///
/// - **System errors**: [`CommandExecution`][Self::CommandExecution], [`NmcliError`][Self::NmcliError]
/// - **Configuration errors**: [`InterfaceNotFound`][Self::InterfaceNotFound], [`InvalidConfiguration`][Self::InvalidConfiguration]
/// - **Connection errors**: [`ConnectionFailed`][Self::ConnectionFailed], [`HotspotCreationFailed`][Self::HotspotCreationFailed]
/// - **State errors**: [`WifiDisabled`][Self::WifiDisabled], [`NoInternetConnectivity`][Self::NoInternetConnectivity]
#[derive(Error, Debug)]
pub enum WifiError {
    /// NetworkManager command failed to execute.
    ///
    /// This typically indicates that `nmcli` is not installed or not in PATH.
    #[error("Failed to execute nmcli command: {0}")]
    CommandExecution(#[from] io::Error),

    /// nmcli command returned an error.
    ///
    /// Contains the error message from NetworkManager.
    #[error("nmcli error: {message}")]
    NmcliError {
        /// The error message from nmcli
        message: String,
    },

    /// The specified wireless interface was not found.
    ///
    /// Verify the interface name with `nmcli device status`.
    #[error("Wireless interface '{0}' not found")]
    InterfaceNotFound(String),

    /// Failed to connect to the specified network.
    ///
    /// Common causes include incorrect password, network out of range,
    /// or authentication failures.
    #[error("Failed to connect to network '{ssid}': {reason}")]
    ConnectionFailed {
        /// The SSID that failed to connect
        ssid: String,
        /// The reason for the failure
        reason: String,
    },

    /// Failed to create hotspot.
    ///
    /// This can occur if the hardware doesn't support AP mode,
    /// or if another connection is interfering.
    #[error("Failed to create hotspot: {0}")]
    HotspotCreationFailed(String),

    /// No internet connectivity detected.
    ///
    /// The device is connected to a network but cannot reach the internet.
    #[error("No internet connectivity")]
    NoInternetConnectivity,

    /// Invalid configuration provided.
    ///
    /// For example, a hotspot password shorter than 8 characters.
    #[error("Invalid configuration: {0}")]
    InvalidConfiguration(String),

    /// The requested operation is not supported.
    ///
    /// Some operations may not be available on certain hardware.
    #[error("Operation not supported: {0}")]
    NotSupported(String),

    /// WiFi is disabled on the system.
    ///
    /// Enable WiFi with [`WifiManager::enable_wifi`][crate::WifiManager::enable_wifi]
    /// or via `nmcli radio wifi on`.
    #[error("WiFi is disabled")]
    WifiDisabled,

    /// A connection profile with this name already exists.
    #[error("Connection '{0}' already exists")]
    ConnectionExists(String),

    /// Timeout waiting for operation to complete.
    ///
    /// Consider increasing the timeout or checking network conditions.
    #[error("Operation timed out: {0}")]
    Timeout(String),

    /// Failed to parse nmcli output.
    ///
    /// This may indicate an incompatible NetworkManager version.
    #[error("Failed to parse nmcli output: {0}")]
    ParseError(String),
}

/// Result type alias for WiFi operations.
///
/// This is equivalent to `Result<T, WifiError>` and is used throughout the library.
///
/// # Example
///
/// ```no_run
/// use rpi_host::{WifiManager, WifiResult};
///
/// fn my_wifi_function() -> WifiResult<String> {
///     let wifi = WifiManager::new()?;
///     let status = wifi.status()?;
///     Ok(status.connection_name.unwrap_or_else(|| "Not connected".to_string()))
/// }
/// ```
pub type WifiResult<T> = Result<T, WifiError>;
