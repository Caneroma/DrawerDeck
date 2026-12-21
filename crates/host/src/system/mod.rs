//! System telemetry sampling, LibreHardwareMonitor sensor parsing, and watch stream.

pub mod lhm;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod mock;
pub mod wake;

#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use deck_protocol::{DiskUsage, SystemSnapshot};
use serde::{Deserialize, Serialize};
use sysinfo::{Disks, MINIMUM_CPU_UPDATE_INTERVAL, Networks, System};
use thiserror::Error;
use tokio::sync::watch;
use tokio::task::JoinHandle;

pub use mock::MockSystemSource;

const LHM_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemConfig {
    pub sample_interval_ms: u64,
    pub lhm_url: Option<String>,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self {
            sample_interval_ms: 1000,
            lhm_url: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SystemError {
    #[error("system sampling failed: {0}")]
    Sampling(String),
}

#[async_trait]
pub trait SystemSource: Send {
    async fn sample(&mut self) -> Result<SystemSnapshot, SystemError>;
}

pub struct SystemService {
    tx: watch::Sender<Option<SystemSnapshot>>,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl SystemService {
    pub fn start(source: Box<dyn SystemSource>, interval: Duration) -> std::sync::Arc<Self> {
        let (tx, _initial_rx) = watch::channel(None);
        let loop_tx = tx.clone();
        let interval = if interval.is_zero() {
            Duration::from_millis(1)
        } else {
            interval
        };
        let task = tokio::spawn(async move {
            let mut ticker = tokio::time::interval(interval);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let mut source = source;
            loop {
                ticker.tick().await;
                match source.sample().await {
                    Ok(mut snapshot) => {
                        snapshot.timestamp_ms = now_ms();
                        loop_tx.send_replace(Some(snapshot));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "system sample failed; keeping previous snapshot");
                    }
                }
            }
        });

        std::sync::Arc::new(Self {
            tx,
            task: Mutex::new(Some(task)),
        })
    }

    pub fn latest(&self) -> Option<SystemSnapshot> {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<Option<SystemSnapshot>> {
        self.tx.subscribe()
    }
}

impl Drop for SystemService {
    fn drop(&mut self) {
        if let Ok(mut task) = self.task.lock()
            && let Some(handle) = task.take()
        {
            handle.abort();
        }
    }
}

pub struct NativeSystemSource {
    lhm_url: Option<String>,
    system: System,
    networks: Networks,
    disks: Disks,
    last_network: Option<(Instant, u64, u64)>,
    last_cpu_refresh: Instant,
    client: Option<reqwest::Client>,
    #[cfg(target_os = "linux")]
    hwmon_root: PathBuf,
    #[cfg(target_os = "linux")]
    enable_nvidia_smi: bool,
    #[cfg(target_os = "linux")]
    net_root: PathBuf,
    wake_targets_override: Option<Vec<deck_protocol::WakeTarget>>,
}

impl NativeSystemSource {
    pub fn new(lhm_url: Option<String>) -> Self {
        let mut system = System::new_all();
        system.refresh_cpu_usage();
        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list();
        let client = reqwest::Client::builder()
            .timeout(LHM_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok();
        Self {
            lhm_url: lhm_url
                .map(|url| url.trim().to_string())
                .filter(|url| !url.is_empty()),
            system,
            networks,
            disks,
            last_network: None,
            last_cpu_refresh: Instant::now(),
            client,
            #[cfg(target_os = "linux")]
            hwmon_root: PathBuf::from("/sys/class/hwmon"),
            #[cfg(target_os = "linux")]
            enable_nvidia_smi: true,
            #[cfg(target_os = "linux")]
            net_root: PathBuf::from("/sys/class/net"),
            wake_targets_override: None,
        }
    }

    /// Override Linux sensor inputs (hwmon directory and `nvidia-smi` toggle).
    /// Production uses `/sys/class/hwmon` and enables `nvidia-smi`; tests use
    /// this to stay deterministic without reading real host sensors.
    #[cfg(target_os = "linux")]
    pub fn with_linux_sources(
        mut self,
        hwmon_root: impl Into<PathBuf>,
        enable_nvidia_smi: bool,
    ) -> Self {
        self.hwmon_root = hwmon_root.into();
        self.enable_nvidia_smi = enable_nvidia_smi;
        self
    }

    /// Override the Linux sysfs network root used to read interface MAC addresses.
    #[cfg(target_os = "linux")]
    pub fn with_linux_net_root(mut self, net_root: impl Into<PathBuf>) -> Self {
        self.net_root = net_root.into();
        self
    }

    /// Override the collected wake targets. Tests use this to keep snapshots deterministic.
    pub fn with_wake_targets(mut self, targets: Vec<deck_protocol::WakeTarget>) -> Self {
        self.wake_targets_override = Some(targets);
        self
    }
}

#[async_trait]
impl SystemSource for NativeSystemSource {
    async fn sample(&mut self) -> Result<SystemSnapshot, SystemError> {
        let wait = MINIMUM_CPU_UPDATE_INTERVAL.saturating_sub(self.last_cpu_refresh.elapsed());
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        self.system.refresh_cpu_usage();
        self.last_cpu_refresh = Instant::now();
        self.system.refresh_memory();
        self.networks.refresh(true);
        self.disks.refresh(true);

        let cpu_usage_percent = clamp_percent(f64::from(self.system.global_cpu_usage()));
        let memory_total_bytes = self.system.total_memory();
        let memory_used_bytes = memory_total_bytes.saturating_sub(self.system.available_memory());

        let (rx_total, tx_total) = network_totals(&self.networks);
        let now = Instant::now();
        let (net_rx_bytes_per_sec, net_tx_bytes_per_sec) = match self.last_network {
            Some((previous_at, previous_rx, previous_tx)) => {
                let elapsed = now.duration_since(previous_at).as_secs_f64();
                let rx_rate = rate(previous_rx, rx_total, elapsed);
                let tx_rate = rate(previous_tx, tx_total, elapsed);
                (rx_rate, tx_rate)
            }
            None => (0.0, 0.0),
        };
        self.last_network = Some((now, rx_total, tx_total));

        let disks = self
            .disks
            .list()
            .iter()
            .filter_map(|disk| {
                let total_bytes = disk.total_space();
                if total_bytes == 0 {
                    return None;
                }
                let used_bytes = total_bytes.saturating_sub(disk.available_space());
                Some(DiskUsage {
                    mount: disk.mount_point().display().to_string(),
                    total_bytes,
                    used_bytes,
                })
            })
            .collect();

        let mut sensors = Vec::new();
        #[cfg(target_os = "linux")]
        let (gpu_usage_percent, gpu_memory_used_bytes, gpu_memory_total_bytes) = {
            let mut gpu_usage_percent = None;
            let mut gpu_memory_used_bytes = None;
            let mut gpu_memory_total_bytes = None;
            if self.enable_nvidia_smi
                && let Some(nvidia) = linux::read_nvidia_gpu().await
            {
                if let Some(sensor) = linux::nvidia_temp_sensor(&nvidia) {
                    sensors.push(sensor);
                }
                gpu_usage_percent = nvidia.utilization_percent;
                gpu_memory_used_bytes = nvidia.memory_used_bytes;
                gpu_memory_total_bytes = nvidia.memory_total_bytes;
            }
            let remaining = linux::MAX_SENSORS.saturating_sub(sensors.len());
            sensors.extend(
                linux::read_hwmon_sensors_from(&self.hwmon_root)
                    .into_iter()
                    .take(remaining),
            );
            (
                gpu_usage_percent,
                gpu_memory_used_bytes,
                gpu_memory_total_bytes,
            )
        };
        #[cfg(not(target_os = "linux"))]
        let (gpu_usage_percent, gpu_memory_used_bytes, gpu_memory_total_bytes): (
            Option<f64>,
            Option<u64>,
            Option<u64>,
        ) = (None, None, None);

        if let (Some(url), Some(client)) = (&self.lhm_url, &self.client) {
            match fetch_lhm(client, url).await {
                Ok(value) => {
                    #[cfg(target_os = "linux")]
                    {
                        let remaining = linux::MAX_SENSORS.saturating_sub(sensors.len());
                        sensors.extend(lhm::parse_lhm_data(&value).into_iter().take(remaining));
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        sensors = lhm::parse_lhm_data(&value);
                    }
                }
                Err(error) => {
                    tracing::debug!(url = %url, error = %error, "LHM fetch failed; continuing without sensors");
                }
            }
        }

        let hostname = System::host_name()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        let os_name = System::long_os_version()
            .or_else(System::os_version)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| "Unknown OS".to_string());

        let wake_targets = match &self.wake_targets_override {
            Some(targets) => targets.clone(),
            None => {
                #[cfg(target_os = "linux")]
                {
                    wake::collect_linux_wake_targets(&self.net_root)
                }
                #[cfg(not(target_os = "linux"))]
                {
                    wake::collect_wake_targets()
                }
            }
        };

        Ok(SystemSnapshot {
            timestamp_ms: now_ms(),
            hostname,
            os_name,
            uptime_secs: System::uptime(),
            cpu_usage_percent,
            memory_used_bytes,
            memory_total_bytes,
            gpu_usage_percent,
            gpu_memory_used_bytes,
            gpu_memory_total_bytes,
            net_rx_bytes_per_sec,
            net_tx_bytes_per_sec,
            sensors,
            disks,
            wake_targets,
        })
    }
}

async fn fetch_lhm(client: &reqwest::Client, url: &str) -> Result<serde_json::Value, String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("unexpected HTTP status {}", response.status()));
    }
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn clamp_percent(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

fn network_totals(networks: &Networks) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for (name, data) in networks.list() {
        if is_loopback_interface(name) {
            continue;
        }
        rx = rx.saturating_add(data.total_received());
        tx = tx.saturating_add(data.total_transmitted());
    }
    (rx, tx)
}

fn is_loopback_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "lo" || lower.starts_with("lo:") || lower.starts_with("loopback")
}

fn rate(previous: u64, current: u64, elapsed_secs: f64) -> f64 {
    if elapsed_secs <= 0.0 {
        return 0.0;
    }
    match current.checked_sub(previous) {
        Some(delta) => (delta as f64 / elapsed_secs).max(0.0),
        None => 0.0,
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}
