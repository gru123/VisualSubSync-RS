#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    #[default]
    Auto,
    Gpu,
    Cpu,
}

impl Device {
    pub fn cpu(self, windows: bool) -> bool {
        !windows || self == Self::Cpu
    }

    pub fn retry(self, windows: bool, cancelled: bool) -> bool {
        windows && self == Self::Auto && !cancelled
    }

    pub fn runtime(self, windows: bool) -> (&'static str, &'static str, u64) {
        if self.cpu(windows) {
            ("cpu-1.9.1.zip", "Whisper CPU", 18_482_556)
        } else {
            ("vulkan-1.9.1.zip", "Whisper Vulkan", 36_867_136)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Device::*;
    #[test]
    fn whisper_modes() {
        assert!(Auto.retry(true, false));
        for mode in [Auto, Gpu, Cpu] {
            assert!(mode.cpu(false));
            assert!(!mode.retry(false, false));
            assert!(!mode.retry(true, true));
            assert_eq!(mode.cpu(true), mode == Cpu);
            assert_eq!(mode.retry(true, false), mode == Auto);
            assert_eq!(mode.runtime(true).0.starts_with("cpu-"), mode == Cpu);
            assert_eq!(
                serde_json::from_value::<super::Device>(serde_json::to_value(mode).unwrap())
                    .unwrap(),
                mode
            );
        }
        assert_eq!(super::Device::default(), Auto);
    }
}
