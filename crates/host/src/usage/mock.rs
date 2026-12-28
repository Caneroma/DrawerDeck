use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{UsageGroup, UsageWindow, WindowKind, WindowStatus};

use super::{ProviderReading, UsageAdapter, UsageFetchError};

pub struct MockUsageAdapter {
    provider_id: &'static str,
    display_name: &'static str,
    plan: String,
    groups: Vec<UsageGroup>,
    poll_interval: Duration,
}

impl MockUsageAdapter {
    pub fn new(
        provider_id: &'static str,
        display_name: &'static str,
        plan: &str,
        groups: Vec<UsageGroup>,
        poll_interval: Duration,
    ) -> Self {
        Self {
            provider_id,
            display_name,
            plan: plan.to_string(),
            groups,
            poll_interval,
        }
    }
}

#[async_trait]
impl UsageAdapter for MockUsageAdapter {
    fn provider_id(&self) -> &'static str {
        self.provider_id
    }

    fn display_name(&self) -> &'static str {
        self.display_name
    }

    fn poll_interval(&self) -> Duration {
        self.poll_interval
    }

    async fn fetch(&self) -> Result<ProviderReading, UsageFetchError> {
        Ok(ProviderReading {
            plan: self.plan.clone(),
            groups: self.groups.clone(),
        })
    }
}

pub fn dev_adapters() -> Vec<Box<dyn UsageAdapter>> {
    vec![
        Box::new(MockUsageAdapter::new(
            "claude",
            "Claude",
            "Dev mock (simulated)",
            vec![UsageGroup {
                id: "claude".into(),
                label: "Claude (simulated)".into(),
                windows: vec![
                    window(
                        "five_hour",
                        "5-hour",
                        WindowKind::FiveHour,
                        18.0,
                        1_800_000_000_000,
                    ),
                    window(
                        "seven_day",
                        "Weekly",
                        WindowKind::Weekly,
                        42.0,
                        1_800_400_000_000,
                    ),
                ],
            }],
            Duration::from_secs(60),
        )),
        Box::new(MockUsageAdapter::new(
            "opencode",
            "OpenCode Go",
            "Dev mock (simulated)",
            vec![UsageGroup {
                id: "opencode".into(),
                label: "OpenCode Go (simulated)".into(),
                windows: vec![
                    window(
                        "rolling",
                        "5-hour",
                        WindowKind::FiveHour,
                        25.0,
                        1_800_010_000_000,
                    ),
                    window(
                        "weekly",
                        "Weekly",
                        WindowKind::Weekly,
                        60.0,
                        1_800_400_000_000,
                    ),
                    window(
                        "monthly",
                        "Monthly",
                        WindowKind::Monthly,
                        10.0,
                        1_802_500_000_000,
                    ),
                ],
            }],
            Duration::from_secs(30),
        )),
        Box::new(MockUsageAdapter::new(
            "codex",
            "Codex",
            "Dev mock (simulated)",
            vec![UsageGroup {
                id: "codex".into(),
                label: "Codex".into(),
                windows: vec![
                    window(
                        "primary",
                        "5 hours",
                        WindowKind::FiveHour,
                        35.0,
                        1_800_010_000_000,
                    ),
                    window(
                        "secondary",
                        "This week",
                        WindowKind::Weekly,
                        20.0,
                        1_800_400_000_000,
                    ),
                ],
            }],
            Duration::from_secs(300),
        )),
        Box::new(MockUsageAdapter::new(
            "antigravity",
            "Antigravity",
            "Dev mock (simulated)",
            vec![
                UsageGroup {
                    id: "gemini".into(),
                    label: "Gemini Models (simulated)".into(),
                    windows: vec![
                        window(
                            "gemini-weekly",
                            "Weekly",
                            WindowKind::Weekly,
                            14.0,
                            1_800_400_000_000,
                        ),
                        window(
                            "gemini-5h",
                            "5-hour",
                            WindowKind::FiveHour,
                            5.0,
                            1_800_010_000_000,
                        ),
                    ],
                },
                UsageGroup {
                    id: "claude".into(),
                    label: "Claude Models (simulated)".into(),
                    windows: vec![
                        window(
                            "claude-weekly",
                            "Weekly",
                            WindowKind::Weekly,
                            11.0,
                            1_800_400_000_000,
                        ),
                        window(
                            "claude-5h",
                            "5-hour",
                            WindowKind::FiveHour,
                            0.0,
                            1_800_010_000_000,
                        ),
                    ],
                },
            ],
            Duration::from_secs(60),
        )),
    ]
}

fn window(
    id: &str,
    label: &str,
    kind: WindowKind,
    used_percent: f64,
    resets_at_ms: u64,
) -> UsageWindow {
    UsageWindow {
        id: id.to_string(),
        label: label.to_string(),
        kind: kind as i32,
        used_percent,
        resets_at_ms,
        status: WindowStatus::Ok as i32,
    }
}
