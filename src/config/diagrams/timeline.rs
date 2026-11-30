use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TimelineConfig {
    pub direction: String,
}

impl Default for TimelineConfig {
    fn default() -> Self {
        Self {
            direction: "LR".to_string(),
        }
    }
}
