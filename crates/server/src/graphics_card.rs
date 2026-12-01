//! Whether this machine has a graphics card the analysis can use (ADR-018): an `NVIDIA`
//! card on `Windows` or `Linux` for x64, known by its driver.

use std::path::Path;

/// On `Windows` the work with the card commits so much memory that the analysis program
/// only tries it on a machine with about 12 GiB or more.
const MEMORY_WINDOWS_NEEDS: u64 = 12 << 30;

/// The library of the driver, where the systems keep it.
const DRIVERS: &[&str] = if cfg!(windows) {
    &["C:/Windows/System32/nvcuda.dll"]
} else {
    &[
        "/usr/lib/x86_64-linux-gnu/libcuda.so.1",
        "/usr/lib64/libcuda.so.1",
        "/usr/lib/libcuda.so.1",
        // Where `WSL` puts it.
        "/usr/lib/wsl/lib/libcuda.so.1",
    ]
};

/// The libraries put beside the analysis program by `scripts/fetch-cuda.sh`.
const DELIVERED: &str = if cfg!(windows) {
    "cuda/onnxruntime.dll"
} else {
    "cuda/libonnxruntime.so"
};

/// Whether the libraries for the card are worth offering on a machine with that memory.
pub(crate) fn usable(memory_bytes: u64) -> bool {
    let supported = cfg!(all(
        target_arch = "x86_64",
        any(windows, target_os = "linux")
    ));
    let enough = !cfg!(windows) || memory_bytes >= MEMORY_WINDOWS_NEEDS;
    supported && enough && DRIVERS.iter().any(|driver| Path::new(driver).is_file())
}

/// Whether they came with the analysis program.
pub(crate) fn delivered(program: &Path) -> bool {
    program.with_file_name("").join(DELIVERED).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_enough_memory_rules_out_windows_only() {
        // Without a driver (as on a build machine) the card is never offered; with too
        // little memory it is never offered on Windows either.
        if cfg!(windows) {
            assert!(!usable(1 << 30));
        }
        if !DRIVERS.iter().any(|driver| Path::new(driver).is_file()) {
            assert!(!usable(u64::MAX));
        }
    }

    #[test]
    fn the_libraries_are_delivered_when_they_lie_beside_the_program() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("analyzer");

        assert!(!delivered(&program));

        let library = folder.path().join(DELIVERED);
        std::fs::create_dir_all(library.parent().unwrap()).unwrap();
        std::fs::write(library, b"library").unwrap();

        assert!(delivered(&program));
    }
}
