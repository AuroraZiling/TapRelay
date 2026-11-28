use crate::updates::Notes;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Downloading(u8),
    Applying,
    CheckFailed,
    DownloadFailed,
    ApplyFailed,
    Unsupported,
}

impl UpdateStatus {
    pub(in crate::gui) fn committing(self) -> bool {
        matches!(self, Self::Downloading(_) | Self::Applying)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UpdateOffer {
    pub tag: String,
    pub installed_package_bytes: Option<u64>,
    pub show_notes: bool,
    pub notes_loading: bool,
    pub notes: Option<Arc<Notes>>,
}

pub(in crate::gui) fn download_size(bytes: u64) -> String {
    let (divisor, unit) = match bytes {
        ..1_000 => return format!("{bytes} B"),
        1_000..1_000_000 => (1_000, "kB"),
        1_000_000..1_000_000_000 => (1_000_000, "MB"),
        _ => (1_000_000_000, "GB"),
    };
    format!("{:.1} {unit}", bytes as f64 / f64::from(divisor))
}

#[cfg(test)]
mod tests {
    use super::download_size;

    #[test]
    fn download_size_uses_decimal_units_without_rounding_small_files_to_zero() {
        assert_eq!(download_size(17), "17 B");
        assert_eq!(download_size(1_500), "1.5 kB");
        assert_eq!(download_size(21_400_000), "21.4 MB");
        assert_eq!(download_size(1_000_000_000), "1.0 GB");
    }
}
