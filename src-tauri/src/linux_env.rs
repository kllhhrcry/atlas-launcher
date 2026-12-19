/// Linux WebKitGTK startup mitigations (Wayland/NVIDIA DMABUF blank-window guard
/// and AppImage CA certificate bundle resolution).
#[cfg(target_os = "linux")]
pub fn configure_linux_display_env() {
    use std::path::Path;

    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let has_nvidia = Path::new("/proc/driver/nvidia/version").exists();
    if is_wayland && has_nvidia && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: Called once at process startup before spawning threads or GTK init.
        unsafe {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }

    if std::env::var_os("SSL_CERT_FILE").is_none() {
        const CANDIDATES: &[&str] = &[
            "/etc/ssl/certs/ca-certificates.crt",
            "/etc/pki/tls/certs/ca-bundle.crt",
            "/etc/ssl/ca-bundle.pem",
        ];
        for path in CANDIDATES {
            if Path::new(path).exists() {
                unsafe {
                    std::env::set_var("SSL_CERT_FILE", path);
                }
                break;
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn configure_linux_display_env() {}
