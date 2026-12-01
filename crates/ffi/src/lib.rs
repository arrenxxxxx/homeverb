//! C ABI for foreground hosts. Calls run on a host worker thread, never the UI thread.

use homeverb_core::SecretBytes;
use homeverb_domain::{Error, Query};
use homeverb_host::{
    ConfirmConnectionLinkRequest, ConfirmIdentityRecoveryRequest, ConfirmLanScanRequest,
    ConnectRequest, ExecuteApprovalRequest, HostRequest, MeijuAcFeatureGrant, MeijuControlGrants,
    MeijuDishwasherCycleGrant, MeijuDishwasherGrant, MeijuFanGrant, MeijuModeGrant,
    MeijuPowerGrant, MeijuTemperatureGrant, PrepareApprovalRequest, PrepareConnectionLinkRequest,
    PrepareLanScanRequest, Session,
};
use homeverb_mock::Scenario;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
use zeroize::Zeroize;

#[cfg(target_os = "android")]
mod android;

struct Host {
    session: Session,
    runtime: Option<tokio::runtime::Runtime>,
}
impl Host {
    fn runtime(&self) -> &tokio::runtime::Runtime {
        self.runtime.as_ref().expect("The host owns its runtime.")
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // System DNS calls on blocking threads can outlive a cancelled operation.
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}
static HOSTS: OnceLock<Mutex<HashMap<u64, Arc<Host>>>> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
fn hosts() -> &'static Mutex<HashMap<u64, Arc<Host>>> {
    HOSTS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schema_version: String,
    data_dir: PathBuf,
    #[serde(default)]
    adapter: AdapterMode,
    allow_mock_writes: bool,
    #[serde(default)]
    meiju_power_grants: Vec<MeijuPowerGrant>,
    #[serde(default)]
    meiju_fan_grants: Vec<MeijuFanGrant>,
    #[serde(default)]
    meiju_mode_grants: Vec<MeijuModeGrant>,
    #[serde(default)]
    meiju_temperature_grants: Vec<MeijuTemperatureGrant>,
    #[serde(default)]
    meiju_ac_feature_grants: Vec<MeijuAcFeatureGrant>,
    #[serde(default)]
    meiju_dishwasher_grants: Vec<MeijuDishwasherGrant>,
    #[serde(default)]
    meiju_dishwasher_cycle_grants: Vec<MeijuDishwasherCycleGrant>,
    #[serde(default)]
    scenario: Scenario,
}

#[derive(Default, Deserialize, PartialEq, Eq)]
enum AdapterMode {
    #[default]
    #[serde(rename = "homeverb.mock")]
    Mock,
    #[serde(rename = "midea.meiju")]
    Meiju,
}

fn error(code: &str, message: &str) -> Value {
    json!(Query::<Value>::from_result(Err(Error::new(code, message))))
}
fn host(id: u64) -> Option<Arc<Host>> {
    hosts().lock().ok()?.get(&id).cloned()
}

fn output(work: impl FnOnce() -> Value) -> *mut c_char {
    let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| {
        error(
            "INTERNAL_ERROR",
            "The native host could not complete the request.",
        )
    });
    CString::new(value.to_string())
        .expect("JSON escapes embedded NUL bytes")
        .into_raw()
}

/// # Safety
/// `input` must point to a valid NUL-terminated UTF-8 string for this call's lifetime.
unsafe fn input_json<T: serde::de::DeserializeOwned>(input: *const c_char) -> Option<T> {
    if input.is_null() {
        return None;
    }
    // The caller owns the input and keeps it alive until this function returns.
    let bytes = unsafe { CStr::from_ptr(input) }.to_bytes();
    if bytes.len() > 1_048_576 {
        return None;
    }
    serde_json::from_slice(bytes).ok()
}

/// Open an explicitly selected host. Configuration comes from trusted application startup.
/// Omitted adapter selection preserves the existing Mock default.
/// # Safety
/// `config` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_open(config: *const c_char) -> *mut c_char {
    output(|| {
        let Some(config) = (unsafe { input_json::<Config>(config) }) else {
            return error("INVALID_ARGUMENT", "Invalid host configuration.");
        };
        if config.schema_version != "1.0" || !config.data_dir.is_absolute() {
            return error(
                "INVALID_ARGUMENT",
                "Use schema version 1.0 and an absolute private data directory.",
            );
        }
        if config.adapter == AdapterMode::Meiju
            && (config.allow_mock_writes || config.scenario != Scenario::Normal)
        {
            return error(
                "INVALID_ARGUMENT",
                "Meiju startup does not accept Mock scenarios or grants.",
            );
        }
        if config.adapter != AdapterMode::Meiju
            && (!config.meiju_power_grants.is_empty()
                || !config.meiju_fan_grants.is_empty()
                || !config.meiju_mode_grants.is_empty()
                || !config.meiju_temperature_grants.is_empty()
                || !config.meiju_ac_feature_grants.is_empty()
                || !config.meiju_dishwasher_grants.is_empty()
                || !config.meiju_dishwasher_cycle_grants.is_empty())
        {
            return error(
                "INVALID_ARGUMENT",
                "Meiju control grants require the Meiju adapter.",
            );
        }
        let (adapter, session) = match config.adapter {
            AdapterMode::Mock => (
                "homeverb.mock",
                homeverb_host::open_mock(
                    &config.data_dir,
                    config.scenario,
                    config.allow_mock_writes,
                )
                .map(Session::new),
            ),
            AdapterMode::Meiju => (
                "midea.meiju",
                homeverb_host::open_meiju_session_with_grants(
                    &config.data_dir,
                    MeijuControlGrants {
                        ac_features: &config.meiju_ac_feature_grants,
                        power: &config.meiju_power_grants,
                        fan: &config.meiju_fan_grants,
                        mode: &config.meiju_mode_grants,
                        temperature: &config.meiju_temperature_grants,
                        dishwasher: &config.meiju_dishwasher_grants,
                        dishwasher_cycle: &config.meiju_dishwasher_cycle_grants,
                    },
                ),
            ),
        };
        let session = match session {
            Ok(session) => session,
            Err(problem) => return json!(Query::<Value>::from_result(Err(problem))),
        };
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(_) => return error("INTERNAL_ERROR", "The native runtime could not start."),
        };
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        match hosts().lock() {
            Ok(mut hosts) => {
                hosts.insert(
                    id,
                    Arc::new(Host {
                        session,
                        runtime: Some(runtime),
                    }),
                );
            }
            Err(_) => return error("INTERNAL_ERROR", "The host registry is unavailable."),
        }
        json!(Query::from_result(Ok(
            json!({"handle": id, "adapter": adapter})
        )))
    })
}

/// Copy a bounded secret and erase the supplied buffer before any operation starts.
/// # Safety
/// A non-NULL pointer with length 1..=256 must be valid writable memory for this call.
unsafe fn take_secret(value: *mut u8, length: usize) -> Option<SecretBytes> {
    if value.is_null() || !(1..=256).contains(&length) {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts_mut(value, length) };
    let secret = SecretBytes::new(bytes.to_vec());
    bytes.zeroize();
    Some(secret)
}

/// Connect the selected account provider using trusted native input, outside general JSON.
/// Free the returned JSON with homeverb_string_free. The caller owns and clears/frees inputs.
/// # Safety
/// Metadata must be NULL or a valid NUL-terminated UTF-8 string. Each non-NULL secret pointer
/// with length 1..=256 must be valid writable memory for that length. Buffers and metadata
/// must not overlap.
/// No other thread may access these buffers during the call. Valid 1..=256 byte buffers
/// are copied and cleared even when metadata/host admission fails. Oversized inputs are
/// not dereferenced; caller cleanup is mandatory on every path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_connect_account(
    handle: u64,
    metadata: *const c_char,
    login: *mut u8,
    login_length: usize,
    password: *mut u8,
    password_length: usize,
) -> *mut c_char {
    output(|| {
        let login = unsafe { take_secret(login, login_length) };
        let password = unsafe { take_secret(password, password_length) };
        let (Some(login), Some(password)) = (login, password) else {
            return error(
                "MIDEA_LOGIN_INPUT_UNSUPPORTED",
                "Provide bounded native account and password buffers.",
            );
        };
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<ConnectRequest>(metadata) }) else {
            return error("INVALID_ARGUMENT", "Invalid account connection metadata.");
        };
        host.runtime()
            .block_on(host.session.connect_account(request, login, password))
    })
}

/// Prepare legacy identity recovery with protected credentials; preparation is not consent.
/// Free the returned JSON with homeverb_string_free. The caller owns and clears/frees inputs.
/// # Safety
/// Metadata must be NULL or a valid NUL-terminated UTF-8 string. Each non-NULL secret pointer
/// with length 1..=256 must be valid writable memory for that length. Buffers and metadata
/// must not overlap.
/// No other thread may access these buffers during the call. Valid 1..=256 byte buffers
/// are copied and cleared even when metadata/host admission fails. Oversized inputs are
/// not dereferenced; caller cleanup is mandatory on every path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_prepare_identity_recovery(
    handle: u64,
    metadata: *const c_char,
    login: *mut u8,
    login_length: usize,
    password: *mut u8,
    password_length: usize,
) -> *mut c_char {
    output(|| {
        let login = unsafe { take_secret(login, login_length) };
        let password = unsafe { take_secret(password, password_length) };
        let (Some(login), Some(password)) = (login, password) else {
            return error(
                "MIDEA_LOGIN_INPUT_UNSUPPORTED",
                "Provide bounded native account and password buffers.",
            );
        };
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<ConnectRequest>(metadata) }) else {
            return error("INVALID_ARGUMENT", "Invalid account connection metadata.");
        };
        host.runtime().block_on(
            host.session
                .prepare_native_identity_recovery(request, login, password),
        )
    })
}

/// Confirm only after actual trusted UI consent to the retained account recovery preview.
/// The host closes after confirmation starts; reopen read-only before further work.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_confirm_identity_recovery(
    handle: u64,
    request: *const c_char,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<ConfirmIdentityRecoveryRequest>(request) })
        else {
            return error("INVALID_ARGUMENT", "Invalid identity recovery metadata.");
        };
        host.runtime()
            .block_on(host.session.confirm_native_identity_recovery(request))
    })
}
/// Dismiss the private preview without changing the saved account.
#[unsafe(no_mangle)]
pub extern "C" fn homeverb_discard_identity_recovery(handle: u64, recovery_id: u64) -> bool {
    host(handle).is_some_and(|host| host.session.discard_native_identity_recovery(recovery_id))
}

/// Prepare an immutable elevated-action preview for trusted user review only.
/// This function is not an ordinary JSON tool; preparation is not consent.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_prepare_approval(
    handle: u64,
    request: *const c_char,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<PrepareApprovalRequest>(request) }) else {
            return error("INVALID_ARGUMENT", "Invalid approval preparation metadata.");
        };
        host.runtime()
            .block_on(host.session.prepare_native_approval(request))
    })
}

/// Trusted UI only: call after explicit user consent to the returned immutable preview.
/// A decoded request consumes its matching pending approval, even on admission failure.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_execute_approved(
    handle: u64,
    request: *const c_char,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<ExecuteApprovalRequest>(request) }) else {
            return error("INVALID_ARGUMENT", "Invalid approval execution metadata.");
        };
        host.runtime()
            .block_on(host.session.execute_native_approved(request))
    })
}

/// Drop a pending preview without touching an already sent command or its receipt.
#[unsafe(no_mangle)]
pub extern "C" fn homeverb_discard_approval(handle: u64, approval_id: u64) -> bool {
    host(handle).is_some_and(|host| host.session.discard_native_approval(approval_id))
}

/// Trusted UI only: preview one selected device and platform-assigned IPv4 network.
/// The address is numeric IPv4 octets (192.168.42.2 = 0xC0A82A02), not memory byte order.
/// The caller obtains platform permission and displays the returned immutable scope.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_prepare_lan_scan(
    handle: u64,
    request: *const c_char,
    local_address: u32,
    prefix_length: u8,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<PrepareLanScanRequest>(request) }) else {
            return error("INVALID_ARGUMENT", "Invalid scan preparation metadata.");
        };
        host.runtime()
            .block_on(
                host.session
                    .prepare_native_lan_scan(request, local_address, prefix_length),
            )
    })
}

/// Call only after actual trusted UI consent and platform interface/permission recheck.
/// A decoded request consumes its matching preview; no endpoint or credential is returned.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_confirm_lan_scan(
    handle: u64,
    request: *const c_char,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<ConfirmLanScanRequest>(request) }) else {
            return error("INVALID_ARGUMENT", "Invalid scan confirmation metadata.");
        };
        host.runtime()
            .block_on(host.session.confirm_native_lan_scan(request))
    })
}

/// Dismiss pending consent. Active scans use homeverb_cancel instead.
#[unsafe(no_mangle)]
pub extern "C" fn homeverb_discard_lan_scan(handle: u64, scan_id: u64) -> bool {
    host(handle).is_some_and(|host| host.session.discard_native_lan_scan(scan_id))
}

/// Trusted UI only: preview an adapter-admitted connection for an existing device.
/// No provider identifiers, endpoints or credentials belong in this public metadata.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_prepare_connection_link(
    handle: u64,
    request: *const c_char,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<PrepareConnectionLinkRequest>(request) }) else {
            return error(
                "INVALID_ARGUMENT",
                "Invalid connection-link preparation metadata.",
            );
        };
        host.runtime()
            .block_on(host.session.prepare_native_connection_link(request))
    })
}

/// Call only after actual trusted UI consent to the retained immutable preview.
/// A decoded request consumes the matching preview, even when admission fails.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_confirm_connection_link(
    handle: u64,
    request: *const c_char,
) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<ConfirmConnectionLinkRequest>(request) }) else {
            return error(
                "INVALID_ARGUMENT",
                "Invalid connection-link confirmation metadata.",
            );
        };
        host.runtime()
            .block_on(host.session.confirm_native_connection_link(request))
    })
}

/// Dismiss pending consent without removing an established connection.
#[unsafe(no_mangle)]
pub extern "C" fn homeverb_discard_connection_link(handle: u64, link_id: u64) -> bool {
    host(handle).is_some_and(|host| host.session.discard_native_connection_link(link_id))
}

/// Execute a request synchronously on a host worker thread. Free the returned string once.
/// # Safety
/// `request` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_call(handle: u64, request: *const c_char) -> *mut c_char {
    output(|| {
        let Some(host) = host(handle) else {
            return error("HOST_CLOSED", "The native host handle is closed.");
        };
        let Some(request) = (unsafe { input_json::<HostRequest>(request) }) else {
            return error("INVALID_ARGUMENT", "Invalid host request.");
        };
        host.runtime().block_on(host.session.call(request))
    })
}

/// # Safety
/// `operation_id` must be NULL or a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_cancel(handle: u64, operation_id: *const c_char) -> bool {
    if operation_id.is_null() {
        return false;
    }
    let Ok(operation_id) = (unsafe { CStr::from_ptr(operation_id) }).to_str() else {
        return false;
    };
    host(handle).is_some_and(|host| host.session.cancel(operation_id))
}

#[unsafe(no_mangle)]
pub extern "C" fn homeverb_set_foreground(handle: u64, foreground: bool) {
    if let Some(host) = host(handle) {
        host.session.set_foreground(foreground);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn homeverb_close(handle: u64) {
    let removed = hosts()
        .lock()
        .ok()
        .and_then(|mut hosts| hosts.remove(&handle));
    if let Some(host) = removed {
        host.session.close();
    }
}

/// # Safety
/// `value` must be NULL or an unfreed output pointer returned by a HomeVerb C function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn homeverb_string_free(value: *mut c_char) {
    if !value.is_null() {
        drop(unsafe { CString::from_raw(value) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        sync::{atomic::AtomicBool, mpsc},
        task::{Context, Wake, Waker},
        time::Duration,
    };

    #[derive(Default)]
    struct CheckRegistry(AtomicBool);

    impl Wake for CheckRegistry {
        fn wake(self: Arc<Self>) {
            self.0.store(hosts().try_lock().is_ok(), Ordering::SeqCst);
        }
    }

    #[test]
    fn close_unlocks_registry_before_waking_calls_and_bounds_final_runtime_drop() {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("homeverb-ffi-close-{}-{id}", std::process::id()));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let core = homeverb_host::open_mock(&dir, Scenario::SlowBeforeSend, true).unwrap();
        let session = Session::new(core);
        let request = |name: &str, request| {
            serde_json::from_value::<HostRequest>(json!({
                "schema_version":"1.0", "operation_id":name, "timeout_ms":60000, "request":request
            }))
            .unwrap()
        };
        let discovery =
            runtime.block_on(session.call(request("discover", json!({"method":"discover"}))));
        assert!(discovery["error"].is_null(), "{discovery}");
        let active = Arc::new(Host {
            session,
            runtime: Some(runtime),
        });
        hosts().lock().unwrap().insert(id, active.clone());

        let wake = Arc::new(CheckRegistry::default());
        let waker = Waker::from(wake.clone());
        let mut work = Box::pin(active.session.call(request("write", json!({
            "method":"execute","command":{
                "schema_version":"1.0","request_id":"slow-write","device_id":homeverb_mock::DEVICE_ID,
                "component_id":"main","capability":"power","action":"set","arguments":{"state":true},
                "connection":"cloud","timeout_ms":60000,"wait_for":"accepted"
            }
        }))));
        {
            let _entered = active.runtime().enter();
            assert!(
                work.as_mut()
                    .poll(&mut Context::from_waker(&waker))
                    .is_pending()
            );
        }
        let (release, blocked) = mpsc::channel::<()>();
        let (started, running) = mpsc::channel();
        active.runtime().spawn_blocking(move || {
            started.send(()).unwrap();
            let _ = blocked.recv();
        });
        running.recv().unwrap();
        homeverb_close(id);
        assert!(wake.0.load(Ordering::SeqCst));
        assert!(host(id).is_none());
        drop(work);

        // The last in-flight caller can own the final Arc after close returns.
        let (done, closed) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            drop(active);
            done.send(()).unwrap();
        });
        let result = closed.recv_timeout(Duration::from_secs(2));
        drop(release);
        thread.join().unwrap();
        result.unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
