//! Remote compute as Preferences and the solves both see it: a connection test to another computer's GPU and the words for its
//! set-up steps, devices and errors (the app side of `bowshock_cfd::remote`). The solves' own sessions are Analyze's.

use bowshock_cfd::remote::{DeviceInfo, RemoteError, RemoteHost, SetupStatus};

use crate::settings::Host;

/// `<gpu> on <host>`.
pub fn device_label(device: &DeviceInfo) -> String {
    format!("{} on {}", device.gpu.as_deref().unwrap_or("no GPU"), device.host)
}

/// The set-up step as a line of text for the screen.
pub fn status_text(status: &SetupStatus) -> String {
    match status {
        SetupStatus::Connecting => "Connecting".to_string(),
        SetupStatus::Checking => "Checking the remote worker".to_string(),
        SetupStatus::Uploading { bytes } => format!("Uploading the worker ({:.1} MB)", *bytes as f64 / 1e6),
        SetupStatus::Building { line } => {
            let line = line.trim();
            if line.is_empty() {
                "Building the worker on the remote".to_string()
            } else {
                format!("Building the worker: {line}")
            }
        }
        SetupStatus::Probing => "Looking for the GPU".to_string(),
        SetupStatus::Ready(device) => format!("Ready: {}", device_label(device)),
    }
}

/// An error of the remote as one line for the screen, with `target` named.
pub fn error_text(target: &str, error: &RemoteError) -> String {
    let what = match error {
        RemoteError::Ssh(e) => format!("could not connect over SSH: {}", e.trim()),
        RemoteError::Setup(e) => format!("could not set up the worker: {}", e.trim()),
        RemoteError::NoGpu(e) => format!("no usable GPU: {}", e.trim()),
        RemoteError::Protocol(e) => format!("the worker misbehaved: {}", e.trim()),
        RemoteError::Solver(e) => e.to_string(),
    };
    format!("Remote GPU {target}: {what}")
}

/// What a connection test reports.
#[derive(Debug, Clone)]
pub enum Probe {
    /// A set-up step.
    Status(String),
    /// The end: `NVIDIA GeForce RTX 3090 on omarchy`, or why not.
    Done(Result<String, String>),
}

/// Tests the connection to `host`, called `name` (provisioning the worker if need be): blocking; `report` gets each step.
pub fn test(host: &Host, name: &str, report: impl Fn(Probe)) -> Probe {
    Probe::Done(
        bowshock_cfd::remote::test_connection(&RemoteHost { target: host.target.clone(), port: host.port }, &|s| report(Probe::Status(status_text(&s))))
            .map(|device| device_label(&device))
            .map_err(|e| error_text(name, &e)),
    )
}
