//! Transport USB natif pour découpeuses vinyle (Silhouette Cameo 3,
//! Graphtec Cutting Pro FC8600 / FC9000) via `nusb`, accompagné d'un
//! simulateur complet (`MockTransport`) et d'outils de diagnostic TX/RX.

use fabcut_core::{MACHINES, USB_PID_CAMEO3, USB_VID_GRAPHTEC};
use nusb::descriptors::{InterfaceDescriptor, TransferType};
use nusb::transfer::{Buffer, Bulk, Direction, In, Out, TransferError};
use nusb::{Device, DeviceInfo, ErrorKind, MaybeFuture};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Codes d'erreur USB stables exposés à l'interface et aux tests.
pub mod error_codes {
    pub const NOT_FOUND: &str = "usb.not_found";
    pub const PERMISSION_DENIED: &str = "usb.permission_denied";
    pub const INTERFACE_BUSY: &str = "usb.interface_busy";
    pub const DISCONNECTED: &str = "usb.disconnected";
    pub const WRITE_FAILED: &str = "usb.write_failed";
    pub const READ_FAILED: &str = "usb.read_failed";
    pub const CANCELLED: &str = "usb.cancelled";
    pub const INVALID_ARGUMENT: &str = "usb.invalid_argument";
    pub const NO_BULK_ENDPOINT: &str = "usb.no_bulk_endpoint";
}

/// Commandes GPGL standards utilisées pour la sonde et l'arrêt sûr.
pub const CMD_STATUS: &[u8] = b"\x1b\x05";
pub const CMD_INIT_RESET: &[u8] = b"\x1b\x04";
pub const CMD_FIRMWARE: &[u8] = b"FG\x03";
pub const CMD_CALIBRATION: &[u8] = b"TB71\x03";
pub const CMD_HOME: &[u8] = b"H\x03";

/// Taille maximale autorisée pour un bloc d'envoi USB (1 Mio).
const MAX_CHUNK_SIZE: usize = 1_048_576;

/// Détail d'un endpoint USB dans les descripteurs de debug.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndpointDetail {
    pub address: u8,
    pub direction: String,
    pub transfer_type: String,
    pub max_packet_size: usize,
}

/// Détail d'une interface USB (et de son alternate setting).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceDetail {
    pub number: u8,
    pub alternate: u8,
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    pub name: Option<String>,
    pub endpoints: Vec<EndpointDetail>,
}

/// Informations complètes sur un périphérique USB détecté (réel ou simulé).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbDeviceInfo {
    pub id: String,
    pub vid: u16,
    pub pid: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub matched_machine_id: Option<String>,
    pub simulated: bool,
    pub bus_id: String,
    pub device_address: u8,
    pub interfaces: Vec<InterfaceDetail>,
}

/// Erreur USB sérialisable à code stable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbError {
    pub code: String,
    pub detail: String,
}

impl UsbError {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }

    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(error_codes::NOT_FOUND, detail)
    }

    pub fn permission_denied(detail: impl Into<String>) -> Self {
        Self::new(error_codes::PERMISSION_DENIED, detail)
    }

    pub fn interface_busy(detail: impl Into<String>) -> Self {
        Self::new(error_codes::INTERFACE_BUSY, detail)
    }

    pub fn disconnected(detail: impl Into<String>) -> Self {
        Self::new(error_codes::DISCONNECTED, detail)
    }

    pub fn write_failed(detail: impl Into<String>) -> Self {
        Self::new(error_codes::WRITE_FAILED, detail)
    }

    pub fn read_failed(detail: impl Into<String>) -> Self {
        Self::new(error_codes::READ_FAILED, detail)
    }

    pub fn cancelled(detail: impl Into<String>) -> Self {
        Self::new(error_codes::CANCELLED, detail)
    }

    pub fn invalid_argument(detail: impl Into<String>) -> Self {
        Self::new(error_codes::INVALID_ARGUMENT, detail)
    }

    pub fn no_bulk_endpoint(detail: impl Into<String>) -> Self {
        Self::new(error_codes::NO_BULK_ENDPOINT, detail)
    }
}

impl fmt::Display for UsbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for UsbError {}

/// Paramètres configurables du transport USB (et surcharges debug).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransportOptions {
    pub chunk_size: usize,
    pub chunk_delay_ms: u64,
    pub read_timeout_ms: u64,
    pub write_timeout_ms: u64,
    pub interface_override: Option<u8>,
    pub ep_out_override: Option<u8>,
    pub ep_in_override: Option<u8>,
}

impl Default for TransportOptions {
    fn default() -> Self {
        Self {
            chunk_size: 4096,
            chunk_delay_ms: 0,
            read_timeout_ms: 1500,
            write_timeout_ms: 5000,
            interface_override: None,
            ep_out_override: None,
            ep_in_override: None,
        }
    }
}

impl TransportOptions {
    /// Valide les options sans jamais les corriger silencieusement.
    pub fn validate(&self) -> Result<(), UsbError> {
        if self.chunk_size == 0 || self.chunk_size > MAX_CHUNK_SIZE {
            return Err(UsbError::invalid_argument(format!(
                "chunk_size={} hors domaine autorisé (1..={MAX_CHUNK_SIZE})",
                self.chunk_size
            )));
        }
        if self.read_timeout_ms == 0 {
            return Err(UsbError::invalid_argument(
                "read_timeout_ms doit être strictement positif",
            ));
        }
        if self.write_timeout_ms == 0 {
            return Err(UsbError::invalid_argument(
                "write_timeout_ms doit être strictement positif",
            ));
        }
        if let Some(ep_out) = self.ep_out_override {
            if ep_out & 0x80 != 0 || ep_out == 0 {
                return Err(UsbError::invalid_argument(format!(
                    "ep_out_override=0x{ep_out:02X} n'est pas une adresse OUT valide (bit 7 = 0, adresse != 0)"
                )));
            }
        }
        if let Some(ep_in) = self.ep_in_override {
            if ep_in & 0x80 == 0 || (ep_in & 0x7F) == 0 {
                return Err(UsbError::invalid_argument(format!(
                    "ep_in_override=0x{ep_in:02X} n'est pas une adresse IN valide (bit 7 = 1, numéro != 0)"
                )));
            }
        }
        Ok(())
    }
}

/// Entrée horodatée du journal de trace USB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceEntry {
    pub seq: u64,
    pub elapsed_ms: u64,
    pub direction: String,
    pub byte_count: usize,
    pub ascii: String,
    pub hex: String,
    pub note: String,
}

/// Résultat d'une interrogation complète (`\x1b\x05`, `FG\x03`, `TB71\x03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeResult {
    pub device: UsbDeviceInfo,
    pub status_raw: Option<String>,
    pub status_hex: Option<String>,
    pub firmware: Option<String>,
    pub calibration: Option<String>,
    pub traces: Vec<TraceEntry>,
}

/// Résultat d'une commande brute envoyée depuis la console debug.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawExchangeResult {
    pub sent_bytes: usize,
    pub response_bytes: Vec<u8>,
    pub response_ascii: String,
    pub response_hex: String,
    pub traces: Vec<TraceEntry>,
}

/// Événement d'avancement émis pendant l'envoi d'un travail GPGL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SendProgress {
    pub sent_bytes: usize,
    pub total_bytes: usize,
    pub percent: f64,
    pub chunk_index: usize,
    pub total_chunks: usize,
    pub state: String,
    pub error: Option<UsbError>,
}

/// Résumé final retourné par `send_job`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendSummary {
    pub sent_bytes: usize,
    pub total_bytes: usize,
    pub chunks_sent: usize,
    pub cancelled: bool,
    pub duration_ms: u64,
    pub traces: Vec<TraceEntry>,
}

/// Formate une tranche d'octets en ASCII lisible avec balises pour les caractères
/// de contrôle GPGL (`<ESC>`, `<ETX>`, `<EOT>`, `<ENQ>`, etc.).
pub fn format_ascii(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            0x00 => out.push_str("<NUL>"),
            0x03 => out.push_str("<ETX>"),
            0x04 => out.push_str("<EOT>"),
            0x05 => out.push_str("<ENQ>"),
            0x0A => out.push_str("<LF>"),
            0x0D => out.push_str("<CR>"),
            0x1B => out.push_str("<ESC>"),
            0x20..=0x7E => out.push(b as char),
            _ => out.push_str(&format!("<0x{b:02X}>")),
        }
    }
    out
}

/// Formate une tranche d'octets en hexadécimal majuscule séparé par des espaces.
pub fn format_hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(bytes.len() * 3 - 1);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        out.push_str(&format!("{b:02X}"));
    }
    out
}

/// Identifie une machine du catalogue `fabcut-core` à partir de ses descripteurs USB.
pub fn match_machine_id(vid: u16, pid: u16, product: Option<&str>) -> Option<String> {
    if let Some(spec) = MACHINES
        .iter()
        .find(|m| m.usb.vid == vid && m.usb.pid == Some(pid))
    {
        return Some(spec.id.to_string());
    }

    let prod_upper = product.map(|s| s.to_ascii_uppercase());
    if let Some(ref prod) = prod_upper {
        if let Some(spec) = MACHINES.iter().find(|m| {
            m.usb.vid == vid
                && !m.usb.product_match.is_empty()
                && prod.contains(&m.usb.product_match.to_ascii_uppercase())
        }) {
            return Some(spec.id.to_string());
        }
    }

    None
}

/// Enregistreur de traces horodatées pour une opération USB.
struct TraceRecorder {
    started: Instant,
    seq: u64,
    entries: Vec<TraceEntry>,
}

impl TraceRecorder {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            seq: 0,
            entries: Vec::new(),
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn push(&mut self, direction: &str, bytes: &[u8], note: impl Into<String>) {
        self.seq += 1;
        self.entries.push(TraceEntry {
            seq: self.seq,
            elapsed_ms: self.elapsed_ms(),
            direction: direction.to_string(),
            byte_count: bytes.len(),
            ascii: format_ascii(bytes),
            hex: format_hex(bytes),
            note: note.into(),
        });
    }

    fn tx(&mut self, bytes: &[u8], note: impl Into<String>) {
        self.push("TX", bytes, note);
    }

    fn rx(&mut self, bytes: &[u8], note: impl Into<String>) {
        self.push("RX", bytes, note);
    }

    fn info(&mut self, note: impl Into<String>) {
        self.push("INFO", &[], note);
    }

    fn err(&mut self, note: impl Into<String>) {
        self.push("ERR", &[], note);
    }

    fn into_vec(self) -> Vec<TraceEntry> {
        self.entries
    }
}

/// Calcule la taille de tampon pour un transfert Bulk IN (`nusb 0.2.9` exige
/// `len > 0` et `len % max_packet_size == 0`).
pub(crate) fn bulk_in_buffer_len(max_packet_size: usize) -> usize {
    if max_packet_size == 0 {
        64
    } else {
        let packets = 64usize.div_ceil(max_packet_size).max(1);
        packets * max_packet_size
    }
}

/// Trait de transport USB abstrait (implémenté par `NusbTransport` et `MockTransport`).
pub trait UsbTransport: Send + Sync {
    fn list_devices(&self, include_all: bool) -> Result<Vec<UsbDeviceInfo>, UsbError>;

    fn probe_device(
        &self,
        device_id: &str,
        opts: &TransportOptions,
    ) -> Result<ProbeResult, UsbError>;

    fn send_raw(
        &self,
        device_id: &str,
        payload: &[u8],
        read_reply: bool,
        opts: &TransportOptions,
    ) -> Result<RawExchangeResult, UsbError>;

    fn send_job(
        &self,
        device_id: &str,
        payload: &[u8],
        opts: &TransportOptions,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(SendProgress),
    ) -> Result<SendSummary, UsbError>;
}

struct ClaimedEndpoints {
    device: UsbDeviceInfo,
    ep_out: nusb::Endpoint<Bulk, Out>,
    ep_in: Option<nusb::Endpoint<Bulk, In>>,
}

/// Implémentation USB native basée sur `nusb 0.2.9` (appels bloquants `.wait()`).
#[derive(Debug, Default, Clone, Copy)]
pub struct NusbTransport;

impl NusbTransport {
    pub fn new() -> Self {
        Self
    }

    fn device_id_for(di: &DeviceInfo) -> String {
        format!(
            "usb://{}:{:03}:{:04x}:{:04x}",
            di.bus_id(),
            di.device_address(),
            di.vendor_id(),
            di.product_id()
        )
    }

    fn map_nusb_error(err: &nusb::Error, context: &str) -> UsbError {
        match err.kind() {
            ErrorKind::Busy => UsbError::interface_busy(format!(
                "{context}: {err}. Sur macOS, CUPS ou un pilote d'impression peut monopoliser l'interface classe 0x07 : mettez la file d'impression en pause ou supprimez-la puis réessayez."
            )),
            ErrorKind::PermissionDenied => {
                UsbError::permission_denied(format!("{context}: {err}"))
            }
            ErrorKind::Disconnected => UsbError::disconnected(format!("{context}: {err}")),
            ErrorKind::NotFound => UsbError::not_found(format!("{context}: {err}")),
            _ => UsbError::write_failed(format!("{context}: {err}")),
        }
    }

    fn map_transfer_error(err: TransferError, is_read: bool, context: &str) -> UsbError {
        match err {
            TransferError::Disconnected => UsbError::disconnected(format!("{context}: {err}")),
            TransferError::InvalidArgument => {
                UsbError::invalid_argument(format!("{context}: {err}"))
            }
            _ if is_read => UsbError::read_failed(format!("{context}: {err}")),
            _ => UsbError::write_failed(format!("{context}: {err}")),
        }
    }

    fn direction_label(dir: Direction) -> &'static str {
        match dir {
            Direction::In => "IN",
            Direction::Out => "OUT",
        }
    }

    fn transfer_type_label(tt: TransferType) -> &'static str {
        match tt {
            TransferType::Control => "Control",
            TransferType::Isochronous => "Isochronous",
            TransferType::Bulk => "Bulk",
            TransferType::Interrupt => "Interrupt",
        }
    }

    fn collect_interfaces_from_device(di: &DeviceInfo, device: &Device) -> Vec<InterfaceDetail> {
        let cfg = device
            .active_configuration()
            .ok()
            .or_else(|| device.configurations().next());
        let Some(cfg) = cfg else {
            return Self::collect_interfaces_fallback(di);
        };

        let mut details = Vec::new();
        for intf in cfg.interface_alt_settings() {
            let name = di
                .interfaces()
                .find(|info| info.interface_number() == intf.interface_number())
                .and_then(|info| info.interface_string().map(ToString::to_string));

            let endpoints = intf
                .endpoints()
                .map(|ep| EndpointDetail {
                    address: ep.address(),
                    direction: Self::direction_label(ep.direction()).to_string(),
                    transfer_type: Self::transfer_type_label(ep.transfer_type()).to_string(),
                    max_packet_size: ep.max_packet_size(),
                })
                .collect();

            details.push(InterfaceDetail {
                number: intf.interface_number(),
                alternate: intf.alternate_setting(),
                class: intf.class(),
                subclass: intf.subclass(),
                protocol: intf.protocol(),
                name,
                endpoints,
            });
        }
        details
    }

    fn collect_interfaces_fallback(di: &DeviceInfo) -> Vec<InterfaceDetail> {
        di.interfaces()
            .map(|info| InterfaceDetail {
                number: info.interface_number(),
                alternate: 0,
                class: info.class(),
                subclass: info.subclass(),
                protocol: info.protocol(),
                name: info.interface_string().map(ToString::to_string),
                endpoints: Vec::new(),
            })
            .collect()
    }

    fn build_device_info(di: &DeviceInfo, inspect_descriptors: bool) -> UsbDeviceInfo {
        let vid = di.vendor_id();
        let pid = di.product_id();
        let product = di.product_string().map(ToString::to_string);
        let interfaces = if inspect_descriptors {
            match di.open().wait() {
                Ok(dev) => Self::collect_interfaces_from_device(di, &dev),
                Err(_) => Self::collect_interfaces_fallback(di),
            }
        } else {
            Self::collect_interfaces_fallback(di)
        };

        UsbDeviceInfo {
            id: Self::device_id_for(di),
            vid,
            pid,
            manufacturer: di.manufacturer_string().map(ToString::to_string),
            product: product.clone(),
            serial: di.serial_number().map(ToString::to_string),
            matched_machine_id: match_machine_id(vid, pid, product.as_deref()),
            simulated: false,
            bus_id: di.bus_id().to_string(),
            device_address: di.device_address(),
            interfaces,
        }
    }

    fn find_device_info(device_id: &str) -> Result<DeviceInfo, UsbError> {
        let iter = nusb::list_devices()
            .wait()
            .map_err(|e| Self::map_nusb_error(&e, "Énumération des périphériques USB"))?;
        iter.into_iter()
            .find(|di| Self::device_id_for(di) == device_id)
            .ok_or_else(|| {
                UsbError::not_found(format!("Périphérique USB introuvable : {device_id}"))
            })
    }

    fn select_bulk_endpoints(
        device: &Device,
        opts: &TransportOptions,
    ) -> Result<(u8, u8, Option<u8>), UsbError> {
        let cfg = device
            .active_configuration()
            .ok()
            .or_else(|| device.configurations().next())
            .ok_or_else(|| {
                UsbError::no_bulk_endpoint("Aucune configuration USB active sur le périphérique")
            })?;

        let alts: Vec<InterfaceDescriptor<'_>> = cfg.interface_alt_settings().collect();

        let extract_bulk = |intf: &InterfaceDescriptor<'_>| -> (Option<u8>, Option<u8>) {
            let mut ep_out = None;
            let mut ep_in = None;
            for ep in intf.endpoints() {
                if ep.transfer_type() == TransferType::Bulk {
                    match ep.direction() {
                        Direction::Out if ep_out.is_none() => ep_out = Some(ep.address()),
                        Direction::In if ep_in.is_none() => ep_in = Some(ep.address()),
                        _ => {}
                    }
                }
            }
            (ep_out, ep_in)
        };

        if let Some(iface_num) = opts.interface_override {
            let intf = alts
                .iter()
                .find(|i| i.interface_number() == iface_num && i.alternate_setting() == 0)
                .or_else(|| alts.iter().find(|i| i.interface_number() == iface_num))
                .ok_or_else(|| {
                    UsbError::not_found(format!(
                        "Interface USB {iface_num} introuvable dans la configuration active"
                    ))
                })?;

            let (auto_out, auto_in) = extract_bulk(intf);
            let ep_out = opts.ep_out_override.or(auto_out).ok_or_else(|| {
                UsbError::no_bulk_endpoint(format!(
                    "Aucun endpoint Bulk OUT sur l'interface {iface_num}"
                ))
            })?;
            let ep_in = opts.ep_in_override.or(auto_in);
            return Ok((iface_num, ep_out, ep_in));
        }

        // Priorité 1 : interface ayant à la fois Bulk OUT et Bulk IN (alternate 0 d'abord).
        let mut fallback_out_only: Option<(u8, u8)> = None;
        for intf in alts
            .iter()
            .filter(|i| i.alternate_setting() == 0)
            .chain(alts.iter().filter(|i| i.alternate_setting() != 0))
        {
            let (auto_out, auto_in) = extract_bulk(intf);
            let ep_out = opts.ep_out_override.or(auto_out);
            let ep_in = opts.ep_in_override.or(auto_in);
            match (ep_out, ep_in) {
                (Some(out_addr), Some(in_addr)) => {
                    return Ok((intf.interface_number(), out_addr, Some(in_addr)));
                }
                (Some(out_addr), None) if fallback_out_only.is_none() => {
                    fallback_out_only = Some((intf.interface_number(), out_addr));
                }
                _ => {}
            }
        }

        if let Some((iface_num, out_addr)) = fallback_out_only {
            return Ok((iface_num, out_addr, opts.ep_in_override));
        }

        Err(UsbError::no_bulk_endpoint(
            "Aucun endpoint Bulk OUT détecté sur ce périphérique USB",
        ))
    }

    fn open_and_claim(
        device_id: &str,
        opts: &TransportOptions,
        traces: &mut TraceRecorder,
    ) -> Result<ClaimedEndpoints, UsbError> {
        let di = Self::find_device_info(device_id)?;
        let device = di
            .open()
            .wait()
            .map_err(|e| Self::map_nusb_error(&e, "Ouverture du périphérique USB"))?;

        if device.active_configuration().is_err() {
            if let Some(first_cfg) = device.configurations().next() {
                let cfg_val = first_cfg.configuration_value();
                traces.info(format!(
                    "Aucune configuration active ; sélection de la configuration {cfg_val}"
                ));
                let _ = device.set_configuration(cfg_val).wait();
            }
        }

        let dev_info = UsbDeviceInfo {
            id: Self::device_id_for(&di),
            vid: di.vendor_id(),
            pid: di.product_id(),
            manufacturer: di.manufacturer_string().map(ToString::to_string),
            product: di.product_string().map(ToString::to_string),
            serial: di.serial_number().map(ToString::to_string),
            matched_machine_id: match_machine_id(
                di.vendor_id(),
                di.product_id(),
                di.product_string(),
            ),
            simulated: false,
            bus_id: di.bus_id().to_string(),
            device_address: di.device_address(),
            interfaces: Self::collect_interfaces_from_device(&di, &device),
        };

        let (iface_num, ep_out_addr, ep_in_addr) = Self::select_bulk_endpoints(&device, opts)?;
        traces.info(format!(
            "Réclamation interface #{iface_num} (Bulk OUT=0x{ep_out_addr:02X}, Bulk IN={})",
            ep_in_addr
                .map(|a| format!("0x{a:02X}"))
                .unwrap_or_else(|| "aucun".to_string())
        ));

        let interface = device
            .detach_and_claim_interface(iface_num)
            .wait()
            .map_err(|e| {
                Self::map_nusb_error(&e, &format!("Réclamation de l'interface USB #{iface_num}"))
            })?;

        let ep_out = interface.endpoint::<Bulk, Out>(ep_out_addr).map_err(|e| {
            Self::map_nusb_error(
                &e,
                &format!("Ouverture endpoint Bulk OUT 0x{ep_out_addr:02X}"),
            )
        })?;

        let ep_in = match ep_in_addr {
            Some(addr) => Some(interface.endpoint::<Bulk, In>(addr).map_err(|e| {
                Self::map_nusb_error(&e, &format!("Ouverture endpoint Bulk IN 0x{addr:02X}"))
            })?),
            None => None,
        };

        Ok(ClaimedEndpoints {
            device: dev_info,
            ep_out,
            ep_in,
        })
    }

    fn write_blocking(
        ep_out: &mut nusb::Endpoint<Bulk, Out>,
        data: &[u8],
        timeout: Duration,
        context: &str,
    ) -> Result<(), UsbError> {
        let completion = ep_out.transfer_blocking(data.to_vec().into(), timeout);
        completion
            .into_result()
            .map(|_| ())
            .map_err(|e| Self::map_transfer_error(e, false, context))
    }

    fn read_blocking(
        ep_in: &mut nusb::Endpoint<Bulk, In>,
        timeout: Duration,
        context: &str,
    ) -> Result<Vec<u8>, UsbError> {
        let req_len = bulk_in_buffer_len(ep_in.max_packet_size());
        let completion = ep_in.transfer_blocking(Buffer::new(req_len), timeout);
        let actual_len = completion.actual_len;
        match completion.status {
            Ok(()) => Ok(completion.buffer[..actual_len].to_vec()),
            Err(TransferError::Cancelled) if actual_len > 0 => {
                Ok(completion.buffer[..actual_len].to_vec())
            }
            Err(err) => Err(Self::map_transfer_error(err, true, context)),
        }
    }

    fn probe_command(
        ep_out: &mut nusb::Endpoint<Bulk, Out>,
        ep_in: &mut Option<nusb::Endpoint<Bulk, In>>,
        cmd: &[u8],
        label: &str,
        opts: &TransportOptions,
        traces: &mut TraceRecorder,
    ) -> Result<Option<Vec<u8>>, UsbError> {
        let write_timeout = Duration::from_millis(opts.write_timeout_ms);
        let read_timeout = Duration::from_millis(opts.read_timeout_ms);

        traces.tx(cmd, format!("Sonde {label}"));
        if let Err(err) =
            Self::write_blocking(ep_out, cmd, write_timeout, &format!("Envoi {label}"))
        {
            traces.err(format!("Échec envoi {label}: {err}"));
            if err.code == error_codes::DISCONNECTED {
                return Err(err);
            }
            return Ok(None);
        }

        let Some(ref mut in_ep) = ep_in else {
            traces.info(format!(
                "Pas d'endpoint Bulk IN pour lire la réponse {label}"
            ));
            return Ok(None);
        };

        match Self::read_blocking(in_ep, read_timeout, &format!("Lecture {label}")) {
            Ok(bytes) => {
                traces.rx(&bytes, format!("Réponse {label}"));
                Ok(Some(bytes))
            }
            Err(err) => {
                traces.err(format!("Pas de réponse {label}: {err}"));
                if err.code == error_codes::DISCONNECTED {
                    return Err(err);
                }
                Ok(None)
            }
        }
    }
}

impl UsbTransport for NusbTransport {
    fn list_devices(&self, include_all: bool) -> Result<Vec<UsbDeviceInfo>, UsbError> {
        let iter = nusb::list_devices()
            .wait()
            .map_err(|e| Self::map_nusb_error(&e, "Énumération des périphériques USB"))?;

        let mut devices = Vec::new();
        for di in iter {
            if !include_all && di.vendor_id() != USB_VID_GRAPHTEC {
                continue;
            }
            devices.push(Self::build_device_info(&di, true));
        }

        devices.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(devices)
    }

    fn probe_device(
        &self,
        device_id: &str,
        opts: &TransportOptions,
    ) -> Result<ProbeResult, UsbError> {
        opts.validate()?;
        let mut traces = TraceRecorder::new();
        let ClaimedEndpoints {
            device,
            mut ep_out,
            mut ep_in,
        } = Self::open_and_claim(device_id, opts, &mut traces)?;

        let status_bytes = Self::probe_command(
            &mut ep_out,
            &mut ep_in,
            CMD_STATUS,
            "statut",
            opts,
            &mut traces,
        )?;
        let firmware_bytes = Self::probe_command(
            &mut ep_out,
            &mut ep_in,
            CMD_FIRMWARE,
            "firmware",
            opts,
            &mut traces,
        )?;
        let calibration_bytes = Self::probe_command(
            &mut ep_out,
            &mut ep_in,
            CMD_CALIBRATION,
            "calibration",
            opts,
            &mut traces,
        )?;

        Ok(ProbeResult {
            device,
            status_raw: status_bytes.as_deref().map(format_ascii),
            status_hex: status_bytes.as_deref().map(format_hex),
            firmware: firmware_bytes.as_deref().map(clean_gpgl_text),
            calibration: calibration_bytes.as_deref().map(clean_gpgl_text),
            traces: traces.into_vec(),
        })
    }

    fn send_raw(
        &self,
        device_id: &str,
        payload: &[u8],
        read_reply: bool,
        opts: &TransportOptions,
    ) -> Result<RawExchangeResult, UsbError> {
        opts.validate()?;
        if payload.is_empty() {
            return Err(UsbError::invalid_argument(
                "La charge utile brute ne peut pas être vide",
            ));
        }

        let mut traces = TraceRecorder::new();
        let ClaimedEndpoints {
            mut ep_out,
            mut ep_in,
            ..
        } = Self::open_and_claim(device_id, opts, &mut traces)?;

        let write_timeout = Duration::from_millis(opts.write_timeout_ms);
        traces.tx(payload, "Commande brute TX");
        Self::write_blocking(&mut ep_out, payload, write_timeout, "Envoi commande brute")?;

        let response_bytes = if read_reply {
            let in_ep = ep_in.as_mut().ok_or_else(|| {
                UsbError::no_bulk_endpoint("Aucun endpoint Bulk IN disponible pour lire la réponse")
            })?;
            let read_timeout = Duration::from_millis(opts.read_timeout_ms);
            let bytes = Self::read_blocking(in_ep, read_timeout, "Lecture réponse commande brute")?;
            traces.rx(&bytes, "Réponse brute RX");
            bytes
        } else {
            Vec::new()
        };

        Ok(RawExchangeResult {
            sent_bytes: payload.len(),
            response_ascii: format_ascii(&response_bytes),
            response_hex: format_hex(&response_bytes),
            response_bytes,
            traces: traces.into_vec(),
        })
    }

    fn send_job(
        &self,
        device_id: &str,
        payload: &[u8],
        opts: &TransportOptions,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(SendProgress),
    ) -> Result<SendSummary, UsbError> {
        opts.validate()?;
        if payload.is_empty() {
            return Err(UsbError::invalid_argument(
                "Le flux GPGL à envoyer ne peut pas être vide",
            ));
        }

        let started = Instant::now();
        let mut traces = TraceRecorder::new();
        let ClaimedEndpoints { mut ep_out, .. } =
            Self::open_and_claim(device_id, opts, &mut traces)?;

        let total_bytes = payload.len();
        let total_chunks = total_bytes.div_ceil(opts.chunk_size);
        let write_timeout = Duration::from_millis(opts.write_timeout_ms);
        let mut sent_bytes = 0usize;
        let mut chunks_sent = 0usize;

        on_progress(SendProgress {
            sent_bytes: 0,
            total_bytes,
            percent: 0.0,
            chunk_index: 0,
            total_chunks,
            state: "sending".to_string(),
            error: None,
        });

        for (idx, chunk) in payload.chunks(opts.chunk_size).enumerate() {
            if cancel.load(Ordering::SeqCst) {
                traces.info("Annulation demandée : arrêt de l'envoi et séquence de retour sûr");
                let stop_timeout = Duration::from_millis(opts.write_timeout_ms.min(1000));
                traces.tx(CMD_INIT_RESET, "Arrêt sûr (reset GPGL)");
                let _ =
                    Self::write_blocking(&mut ep_out, CMD_INIT_RESET, stop_timeout, "Arrêt sûr");
                traces.tx(CMD_HOME, "Arrêt sûr (retour origine)");
                let _ = Self::write_blocking(&mut ep_out, CMD_HOME, stop_timeout, "Retour origine");

                let percent = (sent_bytes as f64 / total_bytes as f64) * 100.0;
                on_progress(SendProgress {
                    sent_bytes,
                    total_bytes,
                    percent,
                    chunk_index: chunks_sent,
                    total_chunks,
                    state: "cancelled".to_string(),
                    error: Some(UsbError::cancelled("Envoi interrompu par l'utilisateur")),
                });

                return Ok(SendSummary {
                    sent_bytes,
                    total_bytes,
                    chunks_sent,
                    cancelled: true,
                    duration_ms: started.elapsed().as_millis() as u64,
                    traces: traces.into_vec(),
                });
            }

            traces.tx(
                chunk,
                format!("Bloc {}/{total_chunks} ({} octets)", idx + 1, chunk.len()),
            );
            if let Err(err) = Self::write_blocking(
                &mut ep_out,
                chunk,
                write_timeout,
                &format!("Envoi bloc {}/{total_chunks}", idx + 1),
            ) {
                traces.err(format!(
                    "Erreur envoi bloc {}/{total_chunks}: {err}",
                    idx + 1
                ));
                let percent = (sent_bytes as f64 / total_bytes as f64) * 100.0;
                on_progress(SendProgress {
                    sent_bytes,
                    total_bytes,
                    percent,
                    chunk_index: chunks_sent,
                    total_chunks,
                    state: "error".to_string(),
                    error: Some(err.clone()),
                });
                return Err(err);
            }

            sent_bytes += chunk.len();
            chunks_sent += 1;
            let percent = (sent_bytes as f64 / total_bytes as f64) * 100.0;
            on_progress(SendProgress {
                sent_bytes,
                total_bytes,
                percent,
                chunk_index: chunks_sent,
                total_chunks,
                state: if chunks_sent == total_chunks {
                    "done".to_string()
                } else {
                    "sending".to_string()
                },
                error: None,
            });

            if opts.chunk_delay_ms > 0 && chunks_sent < total_chunks {
                thread::sleep(Duration::from_millis(opts.chunk_delay_ms));
            }
        }

        traces.info(format!(
            "Travail terminé ({sent_bytes} octets en {chunks_sent} blocs)"
        ));

        Ok(SendSummary {
            sent_bytes,
            total_bytes,
            chunks_sent,
            cancelled: false,
            duration_ms: started.elapsed().as_millis() as u64,
            traces: traces.into_vec(),
        })
    }
}

/// Nettoie une réponse texte GPGL (retire `<ETX>`, `\r`, `\n`).
fn clean_gpgl_text(bytes: &[u8]) -> String {
    let trimmed: Vec<u8> = bytes
        .iter()
        .copied()
        .filter(|&b| b != 0x03 && b != b'\r' && b != b'\n')
        .collect();
    String::from_utf8_lossy(&trimmed).trim().to_string()
}

/// Configuration d'injection d'erreur pour les tests sur `MockTransport`.
#[derive(Debug, Clone)]
struct InjectedFailure {
    after_chunks: usize,
    error: UsbError,
}

/// Simulateur USB intégré reproduisant les 3 découpeuses du catalogue + 1 hub tiers.
#[derive(Debug, Default)]
pub struct MockTransport {
    captured: Mutex<Vec<u8>>,
    stop_sequence: Mutex<Vec<u8>>,
    injected_failure: Mutex<Option<InjectedFailure>>,
}

impl MockTransport {
    pub fn new() -> Self {
        Self::default()
    }

    /// Renvoie la copie exacte des octets de travail reçus lors du dernier `send_job`.
    pub fn captured_bytes(&self) -> Vec<u8> {
        self.captured
            .lock()
            .expect("verrou captured MockTransport")
            .clone()
    }

    /// Renvoie les octets de séquence d'arrêt sûr reçus lors de la dernière annulation.
    pub fn stop_sequence_bytes(&self) -> Vec<u8> {
        self.stop_sequence
            .lock()
            .expect("verrou stop_sequence MockTransport")
            .clone()
    }

    /// Injecte une erreur sur la prochaine opération (`after_chunks = 0` échoue
    /// immédiatement ; `after_chunks = n` échoue avant le `(n + 1)`-ième bloc de `send_job`).
    pub fn inject_error(&self, after_chunks: usize, error: UsbError) {
        *self
            .injected_failure
            .lock()
            .expect("verrou injected_failure MockTransport") = Some(InjectedFailure {
            after_chunks,
            error,
        });
    }

    /// Supprime toute erreur injectée.
    pub fn clear_injected_error(&self) {
        *self
            .injected_failure
            .lock()
            .expect("verrou injected_failure MockTransport") = None;
    }

    fn take_immediate_failure(&self) -> Option<UsbError> {
        let mut guard = self
            .injected_failure
            .lock()
            .expect("verrou injected_failure MockTransport");
        if guard.as_ref().is_some_and(|f| f.after_chunks == 0) {
            guard.take().map(|f| f.error)
        } else {
            None
        }
    }

    fn take_chunk_failure(&self, chunks_sent: usize) -> Option<UsbError> {
        let mut guard = self
            .injected_failure
            .lock()
            .expect("verrou injected_failure MockTransport");
        if guard
            .as_ref()
            .is_some_and(|f| f.after_chunks <= chunks_sent)
        {
            guard.take().map(|f| f.error)
        } else {
            None
        }
    }

    fn simulated_devices() -> Vec<UsbDeviceInfo> {
        vec![
            UsbDeviceInfo {
                id: "sim://silhouette-cameo-3".to_string(),
                vid: USB_VID_GRAPHTEC,
                pid: USB_PID_CAMEO3,
                manufacturer: Some("Silhouette America".to_string()),
                product: Some("Silhouette Cameo 3".to_string()),
                serial: Some("SIM-CAMEO3-001".to_string()),
                matched_machine_id: match_machine_id(
                    USB_VID_GRAPHTEC,
                    USB_PID_CAMEO3,
                    Some("Silhouette Cameo 3"),
                ),
                simulated: true,
                bus_id: "sim-bus-0".to_string(),
                device_address: 1,
                interfaces: vec![InterfaceDetail {
                    number: 0,
                    alternate: 0,
                    class: 0x07,
                    subclass: 0x01,
                    protocol: 0x02,
                    name: Some("Printer / GPGL".to_string()),
                    endpoints: vec![
                        EndpointDetail {
                            address: 0x01,
                            direction: "OUT".to_string(),
                            transfer_type: "Bulk".to_string(),
                            max_packet_size: 64,
                        },
                        EndpointDetail {
                            address: 0x82,
                            direction: "IN".to_string(),
                            transfer_type: "Bulk".to_string(),
                            max_packet_size: 64,
                        },
                    ],
                }],
            },
            UsbDeviceInfo {
                id: "sim://graphtec-fc8600-60".to_string(),
                vid: USB_VID_GRAPHTEC,
                pid: 0x110A,
                manufacturer: Some("Graphtec Corporation".to_string()),
                product: Some("Graphtec FC8600-60".to_string()),
                serial: Some("SIM-FC8600-001".to_string()),
                matched_machine_id: match_machine_id(
                    USB_VID_GRAPHTEC,
                    0x110A,
                    Some("Graphtec FC8600-60"),
                ),
                simulated: true,
                bus_id: "sim-bus-0".to_string(),
                device_address: 2,
                interfaces: vec![InterfaceDetail {
                    number: 0,
                    alternate: 0,
                    class: 0xFF,
                    subclass: 0x00,
                    protocol: 0x00,
                    name: Some("Graphtec USB".to_string()),
                    endpoints: vec![
                        EndpointDetail {
                            address: 0x02,
                            direction: "OUT".to_string(),
                            transfer_type: "Bulk".to_string(),
                            max_packet_size: 512,
                        },
                        EndpointDetail {
                            address: 0x81,
                            direction: "IN".to_string(),
                            transfer_type: "Bulk".to_string(),
                            max_packet_size: 512,
                        },
                    ],
                }],
            },
            UsbDeviceInfo {
                id: "sim://graphtec-fc9000-75".to_string(),
                vid: USB_VID_GRAPHTEC,
                pid: 0x1135,
                manufacturer: Some("Graphtec Corporation".to_string()),
                product: Some("Graphtec FC9000-75".to_string()),
                serial: Some("SIM-FC9000-001".to_string()),
                matched_machine_id: match_machine_id(
                    USB_VID_GRAPHTEC,
                    0x1135,
                    Some("Graphtec FC9000-75"),
                ),
                simulated: true,
                bus_id: "sim-bus-0".to_string(),
                device_address: 3,
                interfaces: vec![InterfaceDetail {
                    number: 0,
                    alternate: 0,
                    class: 0xFF,
                    subclass: 0x00,
                    protocol: 0x00,
                    name: Some("Graphtec USB".to_string()),
                    endpoints: vec![
                        EndpointDetail {
                            address: 0x02,
                            direction: "OUT".to_string(),
                            transfer_type: "Bulk".to_string(),
                            max_packet_size: 512,
                        },
                        EndpointDetail {
                            address: 0x81,
                            direction: "IN".to_string(),
                            transfer_type: "Bulk".to_string(),
                            max_packet_size: 512,
                        },
                    ],
                }],
            },
            UsbDeviceInfo {
                id: "sim://other-hub".to_string(),
                vid: 0x1234,
                pid: 0x5678,
                manufacturer: Some("Generic".to_string()),
                product: Some("Simulated USB Hub".to_string()),
                serial: Some("SIM-HUB-000".to_string()),
                matched_machine_id: None,
                simulated: true,
                bus_id: "sim-bus-0".to_string(),
                device_address: 9,
                interfaces: vec![InterfaceDetail {
                    number: 0,
                    alternate: 0,
                    class: 0x09,
                    subclass: 0x00,
                    protocol: 0x00,
                    name: Some("USB Hub".to_string()),
                    endpoints: vec![EndpointDetail {
                        address: 0x81,
                        direction: "IN".to_string(),
                        transfer_type: "Interrupt".to_string(),
                        max_packet_size: 8,
                    }],
                }],
            },
        ]
    }

    fn find_device(device_id: &str) -> Result<UsbDeviceInfo, UsbError> {
        Self::simulated_devices()
            .into_iter()
            .find(|d| d.id == device_id)
            .ok_or_else(|| {
                UsbError::not_found(format!("Périphérique simulé introuvable : {device_id}"))
            })
    }

    fn verify_bulk_capable(dev: &UsbDeviceInfo, opts: &TransportOptions) -> Result<(), UsbError> {
        let iface = if let Some(num) = opts.interface_override {
            dev.interfaces
                .iter()
                .find(|i| i.number == num)
                .ok_or_else(|| {
                    UsbError::not_found(format!("Interface simulée #{num} introuvable"))
                })?
        } else {
            dev.interfaces
                .first()
                .ok_or_else(|| UsbError::no_bulk_endpoint("Aucune interface sur le périphérique"))?
        };

        let has_bulk_out = opts.ep_out_override.is_some()
            || iface
                .endpoints
                .iter()
                .any(|ep| ep.transfer_type == "Bulk" && ep.direction == "OUT");
        if !has_bulk_out {
            return Err(UsbError::no_bulk_endpoint(format!(
                "Aucun endpoint Bulk OUT sur le périphérique simulé {}",
                dev.id
            )));
        }
        Ok(())
    }

    fn simulated_reply(device_id: &str, payload: &[u8]) -> Vec<u8> {
        match payload {
            CMD_STATUS => b"0\x03".to_vec(),
            CMD_FIRMWARE => match device_id {
                "sim://silhouette-cameo-3" => b"CAMEO3 V1.80 SIM\x03".to_vec(),
                "sim://graphtec-fc8600-60" => b"FC8600-60 V2.40 SIM\x03".to_vec(),
                "sim://graphtec-fc9000-75" => b"FC9000-75 V1.50 SIM\x03".to_vec(),
                _ => b"GENERIC SIM V1.00\x03".to_vec(),
            },
            CMD_CALIBRATION => b"0,0\x03".to_vec(),
            CMD_INIT_RESET => Vec::new(),
            _ => b"OK\x03".to_vec(),
        }
    }
}

impl UsbTransport for MockTransport {
    fn list_devices(&self, include_all: bool) -> Result<Vec<UsbDeviceInfo>, UsbError> {
        let devices = Self::simulated_devices()
            .into_iter()
            .filter(|d| include_all || d.vid == USB_VID_GRAPHTEC)
            .collect();
        Ok(devices)
    }

    fn probe_device(
        &self,
        device_id: &str,
        opts: &TransportOptions,
    ) -> Result<ProbeResult, UsbError> {
        opts.validate()?;
        if let Some(err) = self.take_immediate_failure() {
            return Err(err);
        }
        let device = Self::find_device(device_id)?;
        Self::verify_bulk_capable(&device, opts)?;

        let mut traces = TraceRecorder::new();
        traces.info(format!("Sonde simulateur sur {}", device.id));

        traces.tx(CMD_STATUS, "Sonde statut");
        let status = Self::simulated_reply(device_id, CMD_STATUS);
        traces.rx(&status, "Réponse statut");

        traces.tx(CMD_FIRMWARE, "Sonde firmware");
        let firmware = Self::simulated_reply(device_id, CMD_FIRMWARE);
        traces.rx(&firmware, "Réponse firmware");

        traces.tx(CMD_CALIBRATION, "Sonde calibration");
        let calibration = Self::simulated_reply(device_id, CMD_CALIBRATION);
        traces.rx(&calibration, "Réponse calibration");

        Ok(ProbeResult {
            device,
            status_raw: Some(format_ascii(&status)),
            status_hex: Some(format_hex(&status)),
            firmware: Some(clean_gpgl_text(&firmware)),
            calibration: Some(clean_gpgl_text(&calibration)),
            traces: traces.into_vec(),
        })
    }

    fn send_raw(
        &self,
        device_id: &str,
        payload: &[u8],
        read_reply: bool,
        opts: &TransportOptions,
    ) -> Result<RawExchangeResult, UsbError> {
        opts.validate()?;
        if payload.is_empty() {
            return Err(UsbError::invalid_argument(
                "La charge utile brute ne peut pas être vide",
            ));
        }
        if let Some(err) = self.take_immediate_failure() {
            return Err(err);
        }
        let device = Self::find_device(device_id)?;
        Self::verify_bulk_capable(&device, opts)?;

        let mut traces = TraceRecorder::new();
        traces.tx(payload, "Commande brute TX (simulateur)");

        let response_bytes = if read_reply {
            let reply = Self::simulated_reply(device_id, payload);
            traces.rx(&reply, "Réponse brute RX (simulateur)");
            reply
        } else {
            Vec::new()
        };

        Ok(RawExchangeResult {
            sent_bytes: payload.len(),
            response_ascii: format_ascii(&response_bytes),
            response_hex: format_hex(&response_bytes),
            response_bytes,
            traces: traces.into_vec(),
        })
    }

    fn send_job(
        &self,
        device_id: &str,
        payload: &[u8],
        opts: &TransportOptions,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(SendProgress),
    ) -> Result<SendSummary, UsbError> {
        opts.validate()?;
        if payload.is_empty() {
            return Err(UsbError::invalid_argument(
                "Le flux GPGL à envoyer ne peut pas être vide",
            ));
        }
        let device = Self::find_device(device_id)?;
        Self::verify_bulk_capable(&device, opts)?;

        {
            self.captured
                .lock()
                .expect("verrou captured MockTransport")
                .clear();
            self.stop_sequence
                .lock()
                .expect("verrou stop_sequence MockTransport")
                .clear();
        }

        let started = Instant::now();
        let mut traces = TraceRecorder::new();
        traces.info(format!(
            "Début d'envoi simulé vers {} ({} octets, blocs de {} octets)",
            device.id,
            payload.len(),
            opts.chunk_size
        ));

        let total_bytes = payload.len();
        let total_chunks = total_bytes.div_ceil(opts.chunk_size);
        let mut sent_bytes = 0usize;
        let mut chunks_sent = 0usize;

        on_progress(SendProgress {
            sent_bytes: 0,
            total_bytes,
            percent: 0.0,
            chunk_index: 0,
            total_chunks,
            state: "sending".to_string(),
            error: None,
        });

        for (idx, chunk) in payload.chunks(opts.chunk_size).enumerate() {
            if cancel.load(Ordering::SeqCst) {
                traces.info("Annulation demandée : arrêt de l'envoi et séquence de retour sûr");
                traces.tx(CMD_INIT_RESET, "Arrêt sûr (reset GPGL)");
                traces.tx(CMD_HOME, "Arrêt sûr (retour origine)");
                {
                    let mut stop = self
                        .stop_sequence
                        .lock()
                        .expect("verrou stop_sequence MockTransport");
                    stop.extend_from_slice(CMD_INIT_RESET);
                    stop.extend_from_slice(CMD_HOME);
                }

                let percent = (sent_bytes as f64 / total_bytes as f64) * 100.0;
                on_progress(SendProgress {
                    sent_bytes,
                    total_bytes,
                    percent,
                    chunk_index: chunks_sent,
                    total_chunks,
                    state: "cancelled".to_string(),
                    error: Some(UsbError::cancelled("Envoi interrompu par l'utilisateur")),
                });

                return Ok(SendSummary {
                    sent_bytes,
                    total_bytes,
                    chunks_sent,
                    cancelled: true,
                    duration_ms: started.elapsed().as_millis() as u64,
                    traces: traces.into_vec(),
                });
            }

            if let Some(err) = self.take_chunk_failure(chunks_sent) {
                traces.err(format!("Erreur injectée au bloc {}: {err}", idx + 1));
                let percent = (sent_bytes as f64 / total_bytes as f64) * 100.0;
                on_progress(SendProgress {
                    sent_bytes,
                    total_bytes,
                    percent,
                    chunk_index: chunks_sent,
                    total_chunks,
                    state: "error".to_string(),
                    error: Some(err.clone()),
                });
                return Err(err);
            }

            traces.tx(
                chunk,
                format!("Bloc {}/{total_chunks} ({} octets)", idx + 1, chunk.len()),
            );
            {
                self.captured
                    .lock()
                    .expect("verrou captured MockTransport")
                    .extend_from_slice(chunk);
            }

            sent_bytes += chunk.len();
            chunks_sent += 1;
            let percent = (sent_bytes as f64 / total_bytes as f64) * 100.0;
            on_progress(SendProgress {
                sent_bytes,
                total_bytes,
                percent,
                chunk_index: chunks_sent,
                total_chunks,
                state: if chunks_sent == total_chunks {
                    "done".to_string()
                } else {
                    "sending".to_string()
                },
                error: None,
            });

            if opts.chunk_delay_ms > 0 && chunks_sent < total_chunks {
                thread::sleep(Duration::from_millis(opts.chunk_delay_ms));
            }
        }

        traces.info(format!(
            "Travail simulé terminé ({sent_bytes} octets en {chunks_sent} blocs)"
        ));

        Ok(SendSummary {
            sent_bytes,
            total_bytes,
            chunks_sent,
            cancelled: false,
            duration_ms: started.elapsed().as_millis() as u64,
            traces: traces.into_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabcut_core::{default_machine, default_params, encode_test_cut, machine_with_defaults};

    #[test]
    fn filtering_vid_0b4d_vs_include_all_and_machine_matching() {
        let mock = MockTransport::new();

        let filtered = mock.list_devices(false).expect("listing filtré");
        assert_eq!(filtered.len(), 3);
        assert!(filtered.iter().all(|d| d.vid == USB_VID_GRAPHTEC));
        assert!(filtered.iter().all(|d| d.simulated));

        let ids: Vec<Option<&str>> = filtered
            .iter()
            .map(|d| d.matched_machine_id.as_deref())
            .collect();
        assert_eq!(
            ids,
            vec![
                Some("silhouette-cameo-3"),
                Some("graphtec-fc8600-60"),
                Some("graphtec-fc9000-75"),
            ]
        );

        let all = mock.list_devices(true).expect("listing complet");
        assert_eq!(all.len(), 4);
        let hub = all
            .iter()
            .find(|d| d.id == "sim://other-hub")
            .expect("hub simulé présent quand include_all=true");
        assert_eq!(hub.vid, 0x1234);
        assert_eq!(hub.pid, 0x5678);
        assert_eq!(hub.matched_machine_id, None);
    }

    #[test]
    fn send_test_cut_chunked_has_monotonic_progress_and_exact_byte_integrity() {
        let mock = MockTransport::new();
        let machine = default_machine();
        let params = default_params(&machine);
        let (_tp, gpgl) = encode_test_cut(&machine, &params, None).expect("encodage motif test");
        assert!(
            gpgl.bytes.len() > 64,
            "le motif de test doit couvrir plusieurs blocs de 32 octets"
        );

        let opts = TransportOptions {
            chunk_size: 32,
            ..TransportOptions::default()
        };
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();

        let summary = mock
            .send_job(
                "sim://silhouette-cameo-3",
                &gpgl.bytes,
                &opts,
                &cancel,
                &mut |p| events.push(p),
            )
            .expect("envoi simulé");

        assert!(!summary.cancelled);
        assert_eq!(summary.sent_bytes, gpgl.bytes.len());
        assert_eq!(summary.total_bytes, gpgl.bytes.len());
        assert_eq!(summary.chunks_sent, gpgl.bytes.len().div_ceil(32));
        assert_eq!(mock.captured_bytes(), gpgl.bytes);

        assert!(!events.is_empty());
        assert_eq!(events.first().unwrap().percent, 0.0);
        assert_eq!(events.first().unwrap().state, "sending");
        assert_eq!(events.last().unwrap().percent, 100.0);
        assert_eq!(events.last().unwrap().state, "done");
        assert_eq!(events.last().unwrap().sent_bytes, gpgl.bytes.len());

        for win in events.windows(2) {
            assert!(
                win[1].percent >= win[0].percent,
                "progression non monotone : {} -> {}",
                win[0].percent,
                win[1].percent
            );
            assert!(win[1].sent_bytes >= win[0].sent_bytes);
        }
    }

    #[test]
    fn send_test_cut_graphtec_fc8600_exact_byte_integrity() {
        let mock = MockTransport::new();
        let machine = machine_with_defaults("graphtec-fc8600-60").expect("fc8600");
        let params = default_params(&machine);
        let (_tp, gpgl) = encode_test_cut(&machine, &params, None).expect("encodage fc8600");

        let opts = TransportOptions {
            chunk_size: 32,
            ..TransportOptions::default()
        };
        let cancel = AtomicBool::new(false);
        let summary = mock
            .send_job(
                "sim://graphtec-fc8600-60",
                &gpgl.bytes,
                &opts,
                &cancel,
                &mut |_| {},
            )
            .expect("envoi fc8600");

        assert!(!summary.cancelled);
        assert_eq!(mock.captured_bytes(), gpgl.bytes);
    }

    #[test]
    fn cancel_mid_transfer_stops_cleanly_and_sends_safe_stop_sequence() {
        let mock = MockTransport::new();
        let machine = default_machine();
        let params = default_params(&machine);
        let (_tp, gpgl) = encode_test_cut(&machine, &params, None).expect("encodage motif test");

        let opts = TransportOptions {
            chunk_size: 32,
            ..TransportOptions::default()
        };
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();

        let summary = mock
            .send_job(
                "sim://silhouette-cameo-3",
                &gpgl.bytes,
                &opts,
                &cancel,
                &mut |p| {
                    if p.chunk_index == 2 && p.state == "sending" {
                        cancel.store(true, Ordering::SeqCst);
                    }
                    events.push(p);
                },
            )
            .expect("annulation propre");

        assert!(summary.cancelled);
        assert_eq!(summary.chunks_sent, 2);
        assert_eq!(summary.sent_bytes, 64);
        assert!(summary.sent_bytes < summary.total_bytes);
        assert_eq!(mock.captured_bytes(), gpgl.bytes[..64]);
        assert_eq!(mock.stop_sequence_bytes(), b"\x1b\x04H\x03");

        let last = events.last().expect("événement final");
        assert_eq!(last.state, "cancelled");
        assert_eq!(
            last.error.as_ref().map(|e| e.code.as_str()),
            Some(error_codes::CANCELLED)
        );
        assert!(summary
            .traces
            .iter()
            .any(|t| t.direction == "TX" && t.ascii == "<ESC><EOT>"));
        assert!(summary
            .traces
            .iter()
            .any(|t| t.direction == "TX" && t.ascii == "H<ETX>"));
    }

    #[test]
    fn probe_and_raw_commands_with_ascii_and_hex_formatting() {
        let mock = MockTransport::new();
        let opts = TransportOptions::default();

        let probe = mock
            .probe_device("sim://silhouette-cameo-3", &opts)
            .expect("probe cameo 3");
        assert_eq!(
            probe.device.matched_machine_id.as_deref(),
            Some("silhouette-cameo-3")
        );
        assert_eq!(probe.status_raw.as_deref(), Some("0<ETX>"));
        assert_eq!(probe.status_hex.as_deref(), Some("30 03"));
        assert_eq!(probe.firmware.as_deref(), Some("CAMEO3 V1.80 SIM"));
        assert_eq!(probe.calibration.as_deref(), Some("0,0"));
        assert!(probe.traces.len() >= 6);

        let raw_status = mock
            .send_raw("sim://graphtec-fc9000-75", CMD_STATUS, true, &opts)
            .expect("send_raw status");
        assert_eq!(raw_status.sent_bytes, 2);
        assert_eq!(raw_status.response_bytes, b"0\x03");
        assert_eq!(raw_status.response_ascii, "0<ETX>");
        assert_eq!(raw_status.response_hex, "30 03");

        let raw_fw = mock
            .send_raw("sim://graphtec-fc9000-75", CMD_FIRMWARE, true, &opts)
            .expect("send_raw firmware");
        assert_eq!(raw_fw.response_ascii, "FC9000-75 V1.50 SIM<ETX>");

        let raw_cal = mock
            .send_raw("sim://graphtec-fc8600-60", CMD_CALIBRATION, true, &opts)
            .expect("send_raw calibration");
        assert_eq!(raw_cal.response_bytes, b"0,0\x03");
        assert_eq!(raw_cal.response_ascii, "0,0<ETX>");
        assert_eq!(raw_cal.response_hex, "30 2C 30 03");

        assert_eq!(
            format_ascii(b"\x1b\x05FG\x03\x1b\x04"),
            "<ESC><ENQ>FG<ETX><ESC><EOT>"
        );
        assert_eq!(format_hex(b"\x1b\x05"), "1B 05");
        assert_eq!(format_hex(&[]), "");
    }

    #[test]
    fn stable_error_codes_propagation() {
        let mock = MockTransport::new();
        let opts = TransportOptions::default();

        // usb.not_found
        let err = mock
            .probe_device("sim://unknown-device", &opts)
            .expect_err("device inconnu");
        assert_eq!(err.code, error_codes::NOT_FOUND);

        // usb.no_bulk_endpoint sur le hub tiers
        let err = mock
            .probe_device("sim://other-hub", &opts)
            .expect_err("hub sans bulk");
        assert_eq!(err.code, error_codes::NO_BULK_ENDPOINT);

        // usb.invalid_argument sur chunk_size = 0
        let bad_opts = TransportOptions {
            chunk_size: 0,
            ..TransportOptions::default()
        };
        let err = mock
            .probe_device("sim://silhouette-cameo-3", &bad_opts)
            .expect_err("chunk_size=0 interdit");
        assert_eq!(err.code, error_codes::INVALID_ARGUMENT);

        // usb.invalid_argument sur charge utile vide
        let err = mock
            .send_raw("sim://silhouette-cameo-3", &[], true, &opts)
            .expect_err("payload vide interdit");
        assert_eq!(err.code, error_codes::INVALID_ARGUMENT);

        // usb.interface_busy injectée
        mock.inject_error(0, UsbError::interface_busy("CUPS détient l'interface 0x07"));
        let err = mock
            .probe_device("sim://silhouette-cameo-3", &opts)
            .expect_err("interface occupée");
        assert_eq!(err.code, error_codes::INTERFACE_BUSY);

        // usb.disconnected injectée en plein envoi
        mock.inject_error(1, UsbError::disconnected("Câble débranché"));
        let payload = vec![b'A'; 96];
        let chunked = TransportOptions {
            chunk_size: 32,
            ..TransportOptions::default()
        };
        let cancel = AtomicBool::new(false);
        let mut progress_events = Vec::new();
        let err = mock
            .send_job(
                "sim://silhouette-cameo-3",
                &payload,
                &chunked,
                &cancel,
                &mut |p| progress_events.push(p),
            )
            .expect_err("déconnexion en cours d'envoi");
        assert_eq!(err.code, error_codes::DISCONNECTED);
        let last = progress_events.last().expect("événement erreur");
        assert_eq!(last.state, "error");
        assert_eq!(
            last.error.as_ref().map(|e| e.code.as_str()),
            Some(error_codes::DISCONNECTED)
        );
    }

    #[test]
    fn bulk_in_buffer_len_is_always_nonzero_multiple_of_mps() {
        for mps in [0usize, 8, 16, 32, 48, 64, 512, 1024] {
            let len = bulk_in_buffer_len(mps);
            assert!(len >= 64);
            if mps > 0 {
                assert_eq!(len % mps, 0, "len={len} non multiple de mps={mps}");
            }
        }
    }

    #[test]
    fn transport_options_serde_defaults_and_endpoint_validation() {
        let parsed: TransportOptions = serde_json::from_str("{}").expect("serde default");
        assert_eq!(parsed, TransportOptions::default());
        assert_eq!(parsed.chunk_size, 4096);
        assert_eq!(parsed.chunk_delay_ms, 0);
        assert_eq!(parsed.read_timeout_ms, 1500);
        assert_eq!(parsed.write_timeout_ms, 5000);
        assert!(parsed.validate().is_ok());

        let bad_ep_out = TransportOptions {
            ep_out_override: Some(0x81),
            ..TransportOptions::default()
        };
        assert_eq!(
            bad_ep_out.validate().unwrap_err().code,
            error_codes::INVALID_ARGUMENT
        );

        let bad_ep_in = TransportOptions {
            ep_in_override: Some(0x01),
            ..TransportOptions::default()
        };
        assert_eq!(
            bad_ep_in.validate().unwrap_err().code,
            error_codes::INVALID_ARGUMENT
        );
    }

    #[test]
    fn match_machine_id_handles_pid_and_case_insensitive_product() {
        assert_eq!(
            match_machine_id(USB_VID_GRAPHTEC, USB_PID_CAMEO3, None).as_deref(),
            Some("silhouette-cameo-3")
        );
        assert_eq!(
            match_machine_id(USB_VID_GRAPHTEC, 0x110A, Some("graphtec fc8600-60")).as_deref(),
            Some("graphtec-fc8600-60")
        );
        assert_eq!(
            match_machine_id(USB_VID_GRAPHTEC, 0x1135, Some("FC9000 Series")).as_deref(),
            Some("graphtec-fc9000-75")
        );
        assert_eq!(
            match_machine_id(0x1234, USB_PID_CAMEO3, Some("CAMEO")),
            None
        );
    }
}
