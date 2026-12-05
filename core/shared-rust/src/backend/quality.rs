use super::*;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum DownloadQuality {
    Standard,
    #[default]
    High,
    Lossless,
}

impl DownloadQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::High => "High",
            Self::Lossless => "Lossless",
        }
    }

    pub fn from_label(value: Option<&str>) -> Self {
        match value {
            Some("Standard") => Self::Standard,
            Some("Lossless") => Self::Lossless,
            _ => Self::High,
        }
    }

    pub(super) fn fallback_order(self) -> &'static [Self] {
        match self {
            Self::Standard => &[Self::Standard],
            Self::High => &[Self::High, Self::Standard],
            Self::Lossless => &[Self::Lossless, Self::High, Self::Standard],
        }
    }

    pub(super) fn accepts(self, info: &hires::Info) -> bool {
        match self {
            Self::Standard => !info.lossless() && info.bitrate_kbps.is_some_and(|rate| rate <= 128),
            Self::High => !info.lossless(),
            Self::Lossless => info.lossless(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DownloadQuality;

    #[test]
    fn download_quality_falls_back_only_to_lower_rungs() {
        assert_eq!(
            DownloadQuality::Lossless
                .fallback_order()
                .iter()
                .map(|quality| quality.label())
                .collect::<Vec<_>>(),
            ["Lossless", "High", "Standard"],
        );
        assert_eq!(
            DownloadQuality::High
                .fallback_order()
                .iter()
                .map(|quality| quality.label())
                .collect::<Vec<_>>(),
            ["High", "Standard"],
        );
        assert_eq!(
            DownloadQuality::Standard
                .fallback_order()
                .iter()
                .map(|quality| quality.label())
                .collect::<Vec<_>>(),
            ["Standard"],
        );
    }
}
