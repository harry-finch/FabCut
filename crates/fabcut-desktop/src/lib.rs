//! Bibliothèque de l'application de bureau FabCut (Tauri v2).
//! Expose les commandes IPC de détection, sonde, envoi brut, envoi GPGL avec
//! progression, annulation et traces de diagnostic USB.

pub mod usb;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;
use tauri::State;
use usb::{
    MockTransport, NusbTransport, ProbeResult, RawExchangeResult, SendProgress, SendSummary,
    TraceEntry, TransportOptions, UsbDeviceInfo, UsbError, UsbTransport,
};

/// Nombre maximal d'entrées conservées dans le journal de traces global.
const MAX_STORED_TRACES: usize = 2000;

/// État partagé par les commandes Tauri de la couche USB.
pub struct AppState {
    pub cancel: Arc<AtomicBool>,
    pub sending: Arc<AtomicBool>,
    pub traces: Arc<Mutex<Vec<TraceEntry>>>,
    trace_seq: Arc<AtomicU64>,
    pub mock: Arc<MockTransport>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
            sending: Arc::new(AtomicBool::new(false)),
            traces: Arc::new(Mutex::new(Vec::new())),
            trace_seq: Arc::new(AtomicU64::new(0)),
            mock: Arc::new(MockTransport::new()),
        }
    }

    pub fn append_traces(&self, entries: &[TraceEntry]) {
        append_traces_into(&self.traces, &self.trace_seq, entries);
    }
}

fn append_traces_into(
    store: &Mutex<Vec<TraceEntry>>,
    seq_counter: &AtomicU64,
    entries: &[TraceEntry],
) {
    if entries.is_empty() {
        return;
    }
    let mut guard = store.lock().expect("verrou traces AppState");
    for entry in entries {
        let seq = seq_counter.fetch_add(1, Ordering::SeqCst) + 1;
        let mut cloned = entry.clone();
        cloned.seq = seq;
        guard.push(cloned);
    }
    if guard.len() > MAX_STORED_TRACES {
        let excess = guard.len() - MAX_STORED_TRACES;
        guard.drain(0..excess);
    }
}

fn append_error_trace(
    store: &Mutex<Vec<TraceEntry>>,
    seq_counter: &AtomicU64,
    context: &str,
    err: &UsbError,
) {
    let entry = TraceEntry {
        seq: 0,
        elapsed_ms: 0,
        direction: "ERR".to_string(),
        byte_count: 0,
        ascii: String::new(),
        hex: String::new(),
        note: format!("{context}: {err}"),
    };
    append_traces_into(store, seq_counter, &[entry]);
}

struct SendingGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for SendingGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
async fn usb_list_devices(
    simulate: bool,
    include_all: bool,
    state: State<'_, AppState>,
) -> Result<Vec<UsbDeviceInfo>, UsbError> {
    let mock = Arc::clone(&state.mock);
    tauri::async_runtime::spawn_blocking(move || {
        if simulate {
            mock.list_devices(include_all)
        } else {
            NusbTransport::new().list_devices(include_all)
        }
    })
    .await
    .map_err(|e| UsbError::write_failed(format!("Erreur tâche énumération USB : {e}")))?
}

#[tauri::command]
async fn usb_probe_device(
    device_id: String,
    simulate: bool,
    opts: Option<TransportOptions>,
    state: State<'_, AppState>,
) -> Result<ProbeResult, UsbError> {
    if state.sending.load(Ordering::SeqCst) {
        return Err(UsbError::interface_busy(
            "Un envoi USB est déjà en cours ; attendez sa fin ou annulez-le avant de sonder.",
        ));
    }
    let options = opts.unwrap_or_default();
    let mock = Arc::clone(&state.mock);
    let traces_store = Arc::clone(&state.traces);
    let trace_seq = Arc::clone(&state.trace_seq);

    tauri::async_runtime::spawn_blocking(move || {
        let res = if simulate {
            mock.probe_device(&device_id, &options)
        } else {
            NusbTransport::new().probe_device(&device_id, &options)
        };
        match &res {
            Ok(probe) => append_traces_into(&traces_store, &trace_seq, &probe.traces),
            Err(err) => append_error_trace(&traces_store, &trace_seq, "Sonde USB", err),
        }
        res
    })
    .await
    .map_err(|e| UsbError::read_failed(format!("Erreur tâche sonde USB : {e}")))?
}

#[tauri::command]
async fn usb_send_raw(
    device_id: String,
    payload: Vec<u8>,
    read_reply: bool,
    simulate: bool,
    opts: Option<TransportOptions>,
    state: State<'_, AppState>,
) -> Result<RawExchangeResult, UsbError> {
    if state.sending.load(Ordering::SeqCst) {
        return Err(UsbError::interface_busy(
            "Un envoi USB est déjà en cours ; attendez sa fin ou annulez-le avant une commande brute.",
        ));
    }
    let options = opts.unwrap_or_default();
    let mock = Arc::clone(&state.mock);
    let traces_store = Arc::clone(&state.traces);
    let trace_seq = Arc::clone(&state.trace_seq);

    tauri::async_runtime::spawn_blocking(move || {
        let res = if simulate {
            mock.send_raw(&device_id, &payload, read_reply, &options)
        } else {
            NusbTransport::new().send_raw(&device_id, &payload, read_reply, &options)
        };
        match &res {
            Ok(exchange) => append_traces_into(&traces_store, &trace_seq, &exchange.traces),
            Err(err) => append_error_trace(&traces_store, &trace_seq, "Commande brute USB", err),
        }
        res
    })
    .await
    .map_err(|e| UsbError::write_failed(format!("Erreur tâche commande brute USB : {e}")))?
}

#[tauri::command]
async fn usb_send_job(
    device_id: String,
    payload: Vec<u8>,
    simulate: bool,
    opts: Option<TransportOptions>,
    on_progress: Channel<SendProgress>,
    state: State<'_, AppState>,
) -> Result<SendSummary, UsbError> {
    if state
        .sending
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(UsbError::interface_busy(
            "Un envoi USB est déjà en cours ; annulez-le ou attendez sa fin.",
        ));
    }

    state.cancel.store(false, Ordering::SeqCst);
    let options = opts.unwrap_or_default();
    let cancel = Arc::clone(&state.cancel);
    let sending = Arc::clone(&state.sending);
    let mock = Arc::clone(&state.mock);
    let traces_store = Arc::clone(&state.traces);
    let trace_seq = Arc::clone(&state.trace_seq);

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = SendingGuard { flag: sending };
        let mut emit = |progress: SendProgress| {
            let _ = on_progress.send(progress);
        };

        let res = if simulate {
            mock.send_job(&device_id, &payload, &options, &cancel, &mut emit)
        } else {
            NusbTransport::new().send_job(&device_id, &payload, &options, &cancel, &mut emit)
        };

        match &res {
            Ok(summary) => append_traces_into(&traces_store, &trace_seq, &summary.traces),
            Err(err) => append_error_trace(&traces_store, &trace_seq, "Envoi travail USB", err),
        }
        res
    })
    .await
    .map_err(|e| UsbError::write_failed(format!("Erreur tâche envoi USB : {e}")))?
}

#[tauri::command]
fn usb_cancel_job(state: State<'_, AppState>) -> bool {
    state.cancel.store(true, Ordering::SeqCst);
    true
}

#[tauri::command]
fn usb_get_traces(state: State<'_, AppState>) -> Vec<TraceEntry> {
    state.traces.lock().expect("verrou traces AppState").clone()
}

#[tauri::command]
fn usb_clear_traces(state: State<'_, AppState>) {
    state.traces.lock().expect("verrou traces AppState").clear();
}

#[tauri::command]
fn usb_mock_captured_bytes(state: State<'_, AppState>) -> Vec<u8> {
    state.mock.captured_bytes()
}

/// Point d'entrée principal de l'application Tauri FabCut.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            usb_list_devices,
            usb_probe_device,
            usb_send_raw,
            usb_send_job,
            usb_cancel_job,
            usb_get_traces,
            usb_clear_traces,
            usb_mock_captured_bytes,
        ])
        .run(tauri::generate_context!())
        .expect("échec du démarrage de l'application de bureau FabCut");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_state_traces_append_and_assign_monotonic_seq() {
        let state = AppState::new();
        let probe = state
            .mock
            .probe_device("sim://silhouette-cameo-3", &TransportOptions::default())
            .expect("probe simulée");
        state.append_traces(&probe.traces);
        state.append_traces(&probe.traces);

        let all = state.traces.lock().unwrap().clone();
        assert_eq!(all.len(), probe.traces.len() * 2);
        for (idx, entry) in all.iter().enumerate() {
            assert_eq!(entry.seq, (idx + 1) as u64);
        }
    }
}
