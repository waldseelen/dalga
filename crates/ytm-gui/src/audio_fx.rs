use std::time::Duration;

/// Time left on the sleep timer as a human-readable string.
#[must_use]
pub fn format_remaining(left: Duration) -> String {
    let secs = left.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}

/// Built-in EQ presets for mpv `af=equalizer` filter chains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EqPreset {
    #[default]
    Flat,
    BassBoost,
    Vocal,
    Custom5Band,
    Custom10Band,
}

impl EqPreset {
    /// Get the mpv `af` filter string for this preset.
    #[must_use]
    pub fn filter_string(self) -> &'static str {
        match self {
            Self::Flat => "",
            Self::BassBoost => {
                "equalizer=f=60:width_type=h:width=50:g=6,equalizer=f=120:width_type=h:width=50:g=4"
            }
            Self::Vocal => {
                "equalizer=f=2000:width_type=h:width=1000:g=3,equalizer=f=4000:width_type=h:width=1000:g=2"
            }
            Self::Custom5Band => {
                "equalizer=f=60:width_type=h:width=50:g=0,equalizer=f=230:width_type=h:width=50:g=0,equalizer=f=910:width_type=h:width=50:g=0,equalizer=f=3600:width_type=h:width=50:g=0,equalizer=f=14000:width_type=h:width=50:g=0"
            }
            Self::Custom10Band => {
                "equalizer=f=31:width_type=h:width=50:g=0,equalizer=f=62:width_type=h:width=50:g=0,equalizer=f=125:width_type=h:width=50:g=0,equalizer=f=250:width_type=h:width=50:g=0,equalizer=f=500:width_type=h:width=50:g=0,equalizer=f=1000:width_type=h:width=50:g=0,equalizer=f=2000:width_type=h:width=50:g=0,equalizer=f=4000:width_type=h:width=50:g=0,equalizer=f=8000:width_type=h:width=50:g=0,equalizer=f=16000:width_type=h:width=50:g=0"
            }
        }
    }

    /// Human-readable label for UI.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::BassBoost => "Bass Boost",
            Self::Vocal => "Vocal",
            Self::Custom5Band => "Custom (5-band)",
            Self::Custom10Band => "Custom (10-band)",
        }
    }

    /// All presets for UI iteration.
    pub const ALL: [Self; 5] = [
        Self::Flat,
        Self::BassBoost,
        Self::Vocal,
        Self::Custom5Band,
        Self::Custom10Band,
    ];
}

/// Playback speed range (0.75x to 1.5x, pitch-corrected via mpv `speed` + `scaletempo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackSpeed(pub u8); // stored as integer 75-150 representing 0.75x-1.50x

impl PlaybackSpeed {
    pub const MIN: f64 = 0.75;
    pub const MAX: f64 = 1.50;
    pub const STEP: f64 = 0.05;

    #[must_use]
    pub fn new(value: f64) -> Self {
        let clamped = value.clamp(Self::MIN, Self::MAX);
        let int_val = (clamped * 100.0).round() as u8;
        Self(int_val)
    }

    #[must_use]
    pub fn as_f64(self) -> f64 {
        self.0 as f64 / 100.0
    }

    #[must_use]
    pub fn label(self) -> String {
        format!("{:.2}x", self.as_f64())
    }

    #[must_use]
    pub fn is_normal(self) -> bool {
        self.0 == 100
    }
}

impl Default for PlaybackSpeed {
    fn default() -> Self {
        Self(100)
    }
}

/// Combined audio effects state managed by the player.
#[derive(Debug, Clone, Default)]
pub struct AudioEffects {
    pub eq_preset: EqPreset,
    pub speed: PlaybackSpeed,
}

impl AudioEffects {
    /// Build the full mpv filter chain from current EQ preset.
    #[must_use]
    pub fn build_filter_chain(&self) -> String {
        let mut parts = Vec::new();
        let eq = self.eq_preset.filter_string();
        if !eq.is_empty() {
            parts.push(eq.to_string());
        }
        if !self.speed.is_normal() {
            parts.push(format!("scaletempo=speed={:.2}", self.speed.as_f64()));
        }
        parts.join(",")
    }

    /// Returns true if any non-default effect is active.
    #[must_use]
    pub fn has_active_effects(&self) -> bool {
        !matches!(self.eq_preset, EqPreset::Flat) || !self.speed.is_normal()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eq_preset_filter_strings() {
        assert_eq!(EqPreset::Flat.filter_string(), "");
        assert!(EqPreset::BassBoost.filter_string().contains("equalizer"));
        assert!(EqPreset::Vocal.filter_string().contains("equalizer"));
        assert!(EqPreset::Custom5Band.filter_string().contains("equalizer"));
        assert!(EqPreset::Custom10Band.filter_string().contains("equalizer"));
    }

    #[test]
    fn playback_speed_clamping() {
        assert_eq!(PlaybackSpeed::new(0.5).as_f64(), 0.75);
        assert_eq!(PlaybackSpeed::new(2.0).as_f64(), 1.50);
        assert_eq!(PlaybackSpeed::new(1.0).as_f64(), 1.00);
        assert_eq!(PlaybackSpeed::new(1.25).as_f64(), 1.25);
    }

    #[test]
    fn audio_effects_filter_chain() {
        let fx = AudioEffects {
            eq_preset: EqPreset::BassBoost,
            speed: PlaybackSpeed::new(1.25),
        };
        let chain = fx.build_filter_chain();
        assert!(chain.contains("equalizer"));
        assert!(chain.contains("scaletempo"));
        assert!(chain.contains("speed=1.25"));

        let flat = AudioEffects::default();
        assert_eq!(flat.build_filter_chain(), "");
    }
}
