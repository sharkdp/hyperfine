use serde::Serialize;

#[derive(Debug, Serialize)]
pub(super) struct Metadata {
    hyperfine_version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    pub platform: Platform,
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            hyperfine_version: env!("CARGO_PKG_VERSION"),
            start_time: utc_now(),
            platform: Platform::detect(),
        }
    }
}

fn utc_now() -> Option<String> {
    use std::{fmt::Write, time::SystemTime};

    let now = SystemTime::now();
    now.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    let mut timestamp = String::new();
    write!(&mut timestamp, "{}", humantime::format_rfc3339_seconds(now)).ok()?;
    Some(timestamp)
}

#[derive(Debug, Default, Serialize)]
pub(super) struct Platform {
    #[serde(skip_serializing_if = "Option::is_none")]
    os: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    architecture: Option<String>,
    /// The CPU model, as reported by the operating system.
    #[serde(skip_serializing_if = "Option::is_none")]
    cpu: Option<String>,
    /// The number of logical CPUs available to this process.
    #[serde(skip_serializing_if = "Option::is_none")]
    cores: Option<usize>,
}

impl Platform {
    fn detect() -> Self {
        use platform_info::{PlatformInfo, PlatformInfoAPI, UNameAPI};

        let (os, architecture) = match PlatformInfo::new() {
            Ok(info) => (
                Some(info.sysname().to_string_lossy().into_owned()),
                Some(info.machine().to_string_lossy().into_owned()),
            ),
            Err(_) => (None, None),
        };
        Self {
            os,
            architecture,
            cpu: cpu_model(),
            cores: std::thread::available_parallelism()
                .ok()
                .map(|cores| cores.get()),
        }
    }
}

#[cfg(target_os = "linux")]
fn cpu_model() -> Option<String> {
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    parse_cpu_model(&cpuinfo)
}

/// Extract the CPU model from `/proc/cpuinfo`. The architecture decides which field carries
/// the model name, so try the known spellings in order of specificity.
#[cfg(target_os = "linux")]
fn parse_cpu_model(cpuinfo: &str) -> Option<String> {
    const MODEL_KEYS: [&str; 6] = [
        "model name",
        "cpu model",
        "Hardware",
        "Processor",
        "uarch",
        "cpu",
    ];
    MODEL_KEYS.iter().find_map(|key| {
        cpuinfo.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            let value = value.trim();
            (name.trim() == *key && !value.is_empty()).then(|| value.to_owned())
        })
    })
}

#[cfg(target_os = "macos")]
fn cpu_model() -> Option<String> {
    use std::ffi::CStr;

    // NUL-terminated for the C API.
    let name = b"machdep.cpu.brand_string\0";
    let mut size = 0usize;
    // SAFETY: A null buffer with a size pointer is a valid size query. The sysctl name is
    // NUL-terminated and no buffer is written to.
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr().cast(),
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 || size == 0 {
        return None;
    }
    let mut buffer = vec![0u8; size];
    // SAFETY: The buffer is `size` bytes long, matching the size returned by the query above.
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr().cast(),
            buffer.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 {
        return None;
    }
    buffer.truncate(size);
    let value = CStr::from_bytes_until_nul(&buffer)
        .ok()?
        .to_string_lossy()
        .trim()
        .to_owned();
    (!value.is_empty()).then_some(value)
}

#[cfg(windows)]
fn cpu_model() -> Option<String> {
    use windows_sys::Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
    };

    let sub_key: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0"
        .encode_utf16()
        .collect();
    let value_name: Vec<u16> = "ProcessorNameString\0".encode_utf16().collect();

    let mut size = 0u32;
    // SAFETY: A null data buffer with a size pointer is a valid size query. Both strings are
    // NUL-terminated and stay alive for the duration of the calls.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return None;
    }

    // `size` is reported in bytes, including the terminating NUL.
    let mut buffer = vec![0u16; size.div_ceil(2) as usize];
    // SAFETY: The buffer can hold `size` bytes, as required by the size query above.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }

    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let value = String::from_utf16_lossy(&buffer[..len]);
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn cpu_model() -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
#[test]
fn test_parse_cpu_model() {
    assert_eq!(
        parse_cpu_model("processor\t: 0\nmodel name\t: AMD Ryzen 7 6800H with Radeon Graphics\n"),
        Some("AMD Ryzen 7 6800H with Radeon Graphics".to_owned())
    );
    assert_eq!(
        parse_cpu_model("processor\t: 0\nHardware\t: BCM2835\n"),
        Some("BCM2835".to_owned())
    );
    assert_eq!(
        parse_cpu_model("processor\t: 0\nflags\t\t: fpu vme\n"),
        None
    );
    assert_eq!(parse_cpu_model(""), None);
}
