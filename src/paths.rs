use std::path::PathBuf;

#[cfg(windows)]
pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("Astra")
}

#[cfg(target_os = "macos")]
pub fn app_data_dir() -> PathBuf {
    home_dir().join("Library/Application Support/Astra")
}

#[cfg(target_os = "macos")]
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}
