use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use deck_host::system::lhm::{classify_reading, parse_lhm_data};
use deck_host::system::{
    MockSystemSource, NativeSystemSource, SystemConfig, SystemError, SystemService, SystemSource,
};
use deck_protocol::{HardwareSensor, SensorKind, SystemSnapshot};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const LHM_FIXTURE: &str = include_str!("fixtures/lhm.json");

fn kind_value(kind: SensorKind) -> i32 {
    kind as i32
}

fn find_sensor<'a>(
    sensors: &'a [HardwareSensor],
    kind: SensorKind,
    label: &str,
) -> &'a HardwareSensor {
    sensors
        .iter()
        .find(|sensor| sensor.kind == kind_value(kind) && sensor.label == label)
        .unwrap_or_else(|| panic!("missing sensor {kind:?} {label:?} in {sensors:?}"))
}

#[test]
fn system_config_defaults_and_serde_default() {
    let config = SystemConfig::default();
    assert_eq!(config.sample_interval_ms, 1000);
    assert_eq!(config.lhm_url, None);

    let parsed: SystemConfig = serde_json::from_str("{}").expect("empty config deserializes");
    assert_eq!(parsed.sample_interval_ms, 1000);
    assert_eq!(parsed.lhm_url, None);

    let custom: SystemConfig = serde_json::from_str(
        r#"{"sample_interval_ms": 500, "lhm_url": "http://127.0.0.1:8085/data.json"}"#,
    )
    .expect("custom config deserializes");
    assert_eq!(custom.sample_interval_ms, 500);
    assert_eq!(
        custom.lhm_url.as_deref(),
        Some("http://127.0.0.1:8085/data.json")
    );
}

#[test]
fn parses_lhm_fixture_sensors_and_skips_unavailable_and_disabled() {
    let fixture: serde_json::Value =
        serde_json::from_str(LHM_FIXTURE).expect("fixture is valid JSON");
    let sensors = parse_lhm_data(&fixture);

    let gpu_temp = find_sensor(&sensors, SensorKind::TemperatureC, "GPU Core");
    assert!((gpu_temp.value - 61.0).abs() < 1e-9);
    assert!(gpu_temp.group.contains("NVIDIA GeForce RTX 4080"));

    let cpu_temp = find_sensor(&sensors, SensorKind::TemperatureC, "CPU Package");
    assert!((cpu_temp.value - 55.5).abs() < 1e-9);
    assert!(cpu_temp.group.contains("AMD Ryzen 7 7800X3D"));

    let gpu_load = find_sensor(&sensors, SensorKind::Percent, "GPU Core");
    assert!((gpu_load.value - 33.0).abs() < 1e-9);
    assert_ne!(gpu_load.id, gpu_temp.id);

    let gpu_power = find_sensor(&sensors, SensorKind::PowerW, "GPU Package");
    assert!((gpu_power.value - 120.5).abs() < 1e-9);

    let cpu_fan = find_sensor(&sensors, SensorKind::FanRpm, "CPU Fan");
    assert!((cpu_fan.value - 1200.0).abs() < 1e-9);

    assert!(!sensors.iter().any(|sensor| sensor.label == "Tctl"));
    assert!(
        !sensors
            .iter()
            .any(|sensor| sensor.label == "GPU Memory Junction")
    );
    assert!(
        !sensors
            .iter()
            .any(|sensor| (sensor.value - 99.0).abs() < 1e-9)
    );
    assert_eq!(sensors.len(), 5);

    let mut ids: Vec<&str> = sensors.iter().map(|sensor| sensor.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), sensors.len(), "sensor ids must be unique");
    for sensor in &sensors {
        assert!(!sensor.id.is_empty());
        assert!(!sensor.label.is_empty());
        assert!(!sensor.group.is_empty());
        assert!(sensor.value.is_finite());
    }
}

#[test]
fn lhm_parser_never_panics_on_malformed_data() {
    for value in [
        serde_json::json!(null),
        serde_json::json!({}),
        serde_json::json!({"Text": 5, "Children": "oops"}),
        serde_json::json!({
            "Text": "Sensor",
            "Children": [
                null,
                42,
                {"Text": "Device", "Value": 12.5, "Children": [{"Text": "Odd", "Value": "12.0 W"}]},
                {"Text": "Disabled", "Value": "10.0 °C", "Children": []}
            ]
        }),
    ] {
        let _ = parse_lhm_data(&value);
    }
}

#[test]
fn classify_reading_handles_supported_units_and_ignores_junk() {
    assert_eq!(
        classify_reading("61.0 °C"),
        Some((SensorKind::TemperatureC, 61.0))
    );
    assert_eq!(
        classify_reading("1200 RPM"),
        Some((SensorKind::FanRpm, 1200.0))
    );
    assert_eq!(
        classify_reading("120.5 W"),
        Some((SensorKind::PowerW, 120.5))
    );
    assert_eq!(
        classify_reading("33.0 %"),
        Some((SensorKind::Percent, 33.0))
    );
    assert_eq!(
        classify_reading("1.25 V"),
        Some((SensorKind::VoltageV, 1.25))
    );
    assert_eq!(
        classify_reading("4800 MHz"),
        Some((SensorKind::ClockMhz, 4800.0))
    );
    assert_eq!(classify_reading("33.0%"), Some((SensorKind::Percent, 33.0)));

    for junk in [
        "",
        " ",
        "N/A",
        "n/a",
        "disabled",
        "junk",
        "12",
        "12 bananas",
        "NaN °C",
        "°C",
    ] {
        assert_eq!(classify_reading(junk), None, "expected None for {junk:?}");
    }
}

#[tokio::test]
async fn mock_service_publishes_snapshots_on_watch_channel() {
    let service =
        SystemService::start(Box::new(MockSystemSource::new()), Duration::from_millis(20));
    assert_eq!(service.latest(), None);

    let mut rx = service.subscribe();
    let started = Instant::now();
    let first = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            rx.changed().await.expect("watch sender stays alive");
            if let Some(snapshot) = rx.borrow().clone() {
                break snapshot;
            }
        }
    })
    .await
    .expect("first snapshot within timeout");

    let second = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            rx.changed().await.expect("watch sender stays alive");
            if let Some(snapshot) = rx.borrow().clone()
                && (snapshot.timestamp_ms != first.timestamp_ms
                    || snapshot.cpu_usage_percent != first.cpu_usage_percent)
            {
                break snapshot;
            }
        }
    })
    .await
    .expect("second snapshot within timeout");

    assert!(
        started.elapsed() < Duration::from_millis(500),
        "two snapshots should arrive quickly"
    );
    assert!(first.timestamp_ms > 0);
    assert!(second.timestamp_ms >= first.timestamp_ms);
    assert_eq!(service.latest(), Some(second.clone()));

    let fresh = service.subscribe();
    assert_eq!(fresh.borrow().as_ref(), Some(&second));

    let snapshot = second;
    assert!((0.0..=100.0).contains(&snapshot.cpu_usage_percent));
    assert_eq!(snapshot.memory_total_bytes, 32 * 1024 * 1024 * 1024);
    assert_eq!(
        snapshot.memory_used_bytes,
        (9.5_f64 * 1024.0 * 1024.0 * 1024.0) as u64
    );
    assert_eq!(snapshot.gpu_usage_percent, Some(33.0));
    assert!(snapshot.net_rx_bytes_per_sec > 0.0);
    assert!(snapshot.net_tx_bytes_per_sec > 0.0);
    assert_eq!(snapshot.disks.len(), 1);
    assert!(snapshot.disks[0].total_bytes > 0);
    assert!(snapshot.disks[0].used_bytes <= snapshot.disks[0].total_bytes);
    assert_eq!(snapshot.wake_targets.len(), 1);
    assert_eq!(snapshot.wake_targets[0].mac, "02:00:00:00:00:01");
    assert_eq!(snapshot.wake_targets[0].broadcast, "192.168.1.255");
    assert!(!snapshot.hostname.is_empty());
    assert!(!snapshot.os_name.is_empty());

    let labels: Vec<&str> = snapshot
        .sensors
        .iter()
        .map(|sensor| sensor.label.as_str())
        .collect();
    assert!(labels.iter().any(|label| label.contains("CPU")));
    assert!(labels.iter().any(|label| label.contains("GPU")));
    assert!(labels.iter().any(|label| label.contains("Fan")));

    let cpu_package = find_sensor(&snapshot.sensors, SensorKind::TemperatureC, "CPU Package");
    assert!((cpu_package.value - 52.3).abs() < 1e-9);
    let gpu_core = find_sensor(&snapshot.sensors, SensorKind::TemperatureC, "GPU Core");
    assert!((gpu_core.value - 61.0).abs() < 1e-9);
    let cpu_fan = find_sensor(&snapshot.sensors, SensorKind::FanRpm, "CPU Fan");
    assert!((cpu_fan.value - 1200.0).abs() < 1e-9);
}

struct FailAfterFirst {
    snapshot: Option<SystemSnapshot>,
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl SystemSource for FailAfterFirst {
    async fn sample(&mut self) -> Result<SystemSnapshot, SystemError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match self.snapshot.take() {
            Some(snapshot) => Ok(snapshot),
            None => Err(SystemError::Sampling("source unavailable".into())),
        }
    }
}

#[tokio::test]
async fn service_keeps_previous_snapshot_when_source_errors() {
    let mut mock = MockSystemSource::new();
    let initial = mock.sample().await.expect("mock sample");
    let calls = Arc::new(AtomicUsize::new(0));
    let source = FailAfterFirst {
        snapshot: Some(initial.clone()),
        calls: calls.clone(),
    };

    let service = SystemService::start(Box::new(source), Duration::from_millis(10));
    let mut rx = service.subscribe();
    let first = tokio::time::timeout(Duration::from_millis(500), async {
        loop {
            rx.changed().await.expect("watch sender stays alive");
            if let Some(snapshot) = rx.borrow().clone() {
                break snapshot;
            }
        }
    })
    .await
    .expect("first snapshot");

    assert_eq!(first.cpu_usage_percent, initial.cpu_usage_percent);
    assert!(first.timestamp_ms > 0);

    let deadline = Instant::now() + Duration::from_millis(500);
    while calls.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(calls.load(Ordering::SeqCst) >= 3);
    assert_eq!(service.latest(), Some(first));
}

async fn spawn_json_server(body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test server");
    let addr = listener.local_addr().expect("server address");
    tokio::spawn(async move {
        if let Ok((mut stream, _)) = listener.accept().await {
            let mut request = [0u8; 4096];
            let _ = stream.read(&mut request).await;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });
    format!("http://{addr}/data.json")
}

fn test_native_source(lhm_url: Option<String>) -> NativeSystemSource {
    let source = NativeSystemSource::new(lhm_url);
    #[cfg(target_os = "linux")]
    let source = source
        .with_linux_sources("/nonexistent/deck-test-hwmon", false)
        .with_linux_net_root("/nonexistent/deck-test-net");
    source
}

#[tokio::test]
async fn native_source_samples_base_metrics_without_lhm() {
    let mut source = test_native_source(None);
    let snapshot = tokio::time::timeout(Duration::from_secs(3), source.sample())
        .await
        .expect("native sample within timeout")
        .expect("native sample succeeds");

    assert!(snapshot.timestamp_ms > 0);
    assert!(snapshot.memory_total_bytes > 0);
    assert!(snapshot.memory_used_bytes <= snapshot.memory_total_bytes);
    assert!(snapshot.cpu_usage_percent.is_finite());
    assert!((0.0..=100.0).contains(&snapshot.cpu_usage_percent));
    assert!(snapshot.gpu_usage_percent.is_none());
    assert!(snapshot.sensors.is_empty());
    assert!(snapshot.wake_targets.is_empty());
    assert!(snapshot.net_rx_bytes_per_sec >= 0.0);
    assert!(snapshot.net_tx_bytes_per_sec >= 0.0);
    for disk in &snapshot.disks {
        assert!(disk.total_bytes > 0);
        assert!(disk.used_bytes <= disk.total_bytes);
        assert!(!disk.mount.is_empty());
    }
}

#[tokio::test]
async fn native_source_includes_wake_targets_in_snapshot() {
    let targets = vec![deck_protocol::WakeTarget {
        mac: "aa:bb:cc:dd:ee:01".to_string(),
        broadcast: "192.168.1.255".to_string(),
    }];
    let mut source = test_native_source(None).with_wake_targets(targets.clone());
    let snapshot = tokio::time::timeout(Duration::from_secs(3), source.sample())
        .await
        .expect("native sample within timeout")
        .expect("native sample succeeds");

    assert_eq!(snapshot.wake_targets, targets);
}

#[tokio::test]
async fn native_source_attaches_lhm_sensors_from_http_json() {
    let url = spawn_json_server(LHM_FIXTURE.to_string()).await;
    let mut source = test_native_source(Some(url));
    let snapshot = tokio::time::timeout(Duration::from_secs(3), source.sample())
        .await
        .expect("native sample within timeout")
        .expect("native sample succeeds");

    assert!(snapshot.memory_total_bytes > 0);
    assert!(!snapshot.sensors.is_empty());
    let cpu_temp = find_sensor(&snapshot.sensors, SensorKind::TemperatureC, "CPU Package");
    assert!((cpu_temp.value - 55.5).abs() < 1e-9);
    let gpu_temp = find_sensor(&snapshot.sensors, SensorKind::TemperatureC, "GPU Core");
    assert!((gpu_temp.value - 61.0).abs() < 1e-9);
    let gpu_power = find_sensor(&snapshot.sensors, SensorKind::PowerW, "GPU Package");
    assert!((gpu_power.value - 120.5).abs() < 1e-9);
}

#[tokio::test]
async fn native_source_returns_base_snapshot_when_lhm_unreachable() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    drop(listener);
    let mut source = test_native_source(Some(format!("http://{addr}/data.json")));

    let snapshot = tokio::time::timeout(Duration::from_secs(3), source.sample())
        .await
        .expect("unreachable LHM must not block beyond timeout")
        .expect("base snapshot still succeeds");

    assert!(snapshot.memory_total_bytes > 0);
    assert!(snapshot.sensors.is_empty());
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn native_source_attaches_linux_hwmon_sensors() {
    let dir = tempfile::tempdir().expect("temp dir");
    let k10 = dir.path().join("hwmon0");
    std::fs::create_dir_all(&k10).expect("create hwmon dir");
    std::fs::write(k10.join("name"), "k10temp\n").expect("write name");
    std::fs::write(k10.join("temp1_input"), "49750\n").expect("write temp");
    let gpu = dir.path().join("hwmon1");
    std::fs::create_dir_all(&gpu).expect("create hwmon dir");
    std::fs::write(gpu.join("name"), "amdgpu\n").expect("write name");
    std::fs::write(gpu.join("temp1_input"), "47000\n").expect("write temp");
    std::fs::write(gpu.join("temp1_label"), "edge\n").expect("write label");

    let mut source = NativeSystemSource::new(None).with_linux_sources(dir.path(), false);
    let snapshot = tokio::time::timeout(Duration::from_secs(3), source.sample())
        .await
        .expect("native sample within timeout")
        .expect("native sample succeeds");

    let cpu = find_sensor(&snapshot.sensors, SensorKind::TemperatureC, "CPU Tctl");
    assert_eq!(cpu.group, "CPU");
    assert!((cpu.value - 49.75).abs() < 1e-9);
    let gpu = find_sensor(&snapshot.sensors, SensorKind::TemperatureC, "GPU edge");
    assert_eq!(gpu.group, "GPU");
    assert!((gpu.value - 47.0).abs() < 1e-9);
    assert!(snapshot.gpu_usage_percent.is_none());
    assert!(snapshot.gpu_memory_used_bytes.is_none());
    assert!(snapshot.gpu_memory_total_bytes.is_none());
}
