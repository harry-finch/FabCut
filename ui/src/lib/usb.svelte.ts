// Client USB Tauri v2 + mode simulateur + mode debug USB.
// En mode bureau (`isTauri() === true`), toutes les opérations passent par les
// commandes Rust `nusb` / `MockTransport` de `crates/fabcut-desktop`.
// En mode navigateur (`npm run dev`), la liaison USB réelle est clairement
// signalée comme réservée à l'application de bureau, tandis que le simulateur
// et le mode debug restent essayables localement.

import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { storageKey } from './app';
import { cutting, downloadBlob } from './cutting.svelte';
import { engine } from './engine.svelte';
import type {
  ProbeResult,
  RawExchangeResult,
  SendProgress,
  SendSummary,
  TraceEntry,
  TransportOptions,
  UsbDeviceInfo,
  UsbError,
} from './types';

export type UsbStatus = 'disconnected' | 'ready' | 'sending' | 'cancelled' | 'error';

const DEBUG_KEY = storageKey('usb.debug.v1');
const SIM_KEY = storageKey('usb.simulate.v1');

function readBool(key: string, fallback: boolean): boolean {
  try {
    const v = localStorage.getItem(key);
    if (v === '1') return true;
    if (v === '0') return false;
  } catch {
    /* ignoré */
  }
  return fallback;
}

function writeBool(key: string, v: boolean) {
  try {
    localStorage.setItem(key, v ? '1' : '0');
  } catch {
    /* ignoré */
  }
}

export function fmtHex16(v: number): string {
  return `0x${v.toString(16).toUpperCase().padStart(4, '0')}`;
}

export function fmtHex8(v: number): string {
  return `0x${v.toString(16).toUpperCase().padStart(2, '0')}`;
}

export function bytesToAscii(bytes: Uint8Array | number[]): string {
  const out: string[] = [];
  for (const b of bytes) {
    if (b === 0x03) out.push('<ETX>');
    else if (b === 0x04) out.push('<EOT>');
    else if (b === 0x05) out.push('<ENQ>');
    else if (b === 0x1b) out.push('<ESC>');
    else if (b === 0x0a) out.push('<LF>');
    else if (b === 0x0d) out.push('<CR>');
    else if (b >= 0x20 && b <= 0x7e) out.push(String.fromCharCode(b));
    else out.push(`\\x${b.toString(16).padStart(2, '0')}`);
  }
  return out.join('');
}

export function bytesToHex(bytes: Uint8Array | number[]): string {
  return Array.from(bytes, (b) => b.toString(16).toUpperCase().padStart(2, '0')).join(' ');
}

/** Convertit une saisie console avec séquences `\xHH`, `\n`, `\r`, `\t` en octets. */
export function parseRawCommand(input: string): number[] {
  const out: number[] = [];
  for (let i = 0; i < input.length; i++) {
    if (input[i] === '\\' && i + 1 < input.length) {
      const next = input[i + 1];
      if (next === 'x' && i + 3 < input.length) {
        const hex = input.slice(i + 2, i + 4);
        const parsed = Number.parseInt(hex, 16);
        if (!Number.isNaN(parsed)) {
          out.push(parsed);
          i += 3;
          continue;
        }
      } else if (next === 'n') {
        out.push(0x0a);
        i += 1;
        continue;
      } else if (next === 'r') {
        out.push(0x0d);
        i += 1;
        continue;
      } else if (next === 't') {
        out.push(0x09);
        i += 1;
        continue;
      } else if (next === '\\') {
        out.push(0x5c);
        i += 1;
        continue;
      }
    }
    const code = input.charCodeAt(i);
    out.push(code & 0xff);
  }
  return out;
}

function normalizeError(err: unknown): UsbError {
  if (err && typeof err === 'object' && 'code' in err) {
    const e = err as { code?: unknown; detail?: unknown };
    return { code: String(e.code ?? 'usb.write_failed'), detail: String(e.detail ?? '') };
  }
  if (typeof err === 'string') {
    try {
      const parsed = JSON.parse(err) as Partial<UsbError>;
      if (parsed.code) return { code: parsed.code, detail: parsed.detail ?? '' };
    } catch {
      /* chaîne simple */
    }
    return { code: 'usb.write_failed', detail: err };
  }
  return { code: 'usb.write_failed', detail: String(err) };
}

const BROWSER_MOCK_DEVICES: UsbDeviceInfo[] = [
  {
    id: 'sim://silhouette-cameo-3',
    vid: 0x0b4d,
    pid: 0x112f,
    manufacturer: 'Graphtec / Silhouette (SIM)',
    product: 'Silhouette Cameo 3',
    serial: 'SIM-CAMEO3-001',
    matched_machine_id: 'silhouette-cameo-3',
    simulated: true,
    bus_id: 'sim-bus-0',
    device_address: 1,
    interfaces: [
      {
        number: 0,
        alternate: 0,
        class: 0x07,
        subclass: 0x01,
        protocol: 0x02,
        name: 'Printer Bidirectional (SIM)',
        endpoints: [
          { address: 0x01, direction: 'OUT', transfer_type: 'Bulk', max_packet_size: 64 },
          { address: 0x82, direction: 'IN', transfer_type: 'Bulk', max_packet_size: 64 },
        ],
      },
    ],
  },
  {
    id: 'sim://graphtec-fc8600-60',
    vid: 0x0b4d,
    pid: 0x110a,
    manufacturer: 'Graphtec Corporation (SIM)',
    product: 'Graphtec FC8600-60',
    serial: 'SIM-FC8600-001',
    matched_machine_id: 'graphtec-fc8600-60',
    simulated: true,
    bus_id: 'sim-bus-0',
    device_address: 2,
    interfaces: [
      {
        number: 0,
        alternate: 0,
        class: 0x07,
        subclass: 0x01,
        protocol: 0x02,
        name: 'Printer Bidirectional (SIM)',
        endpoints: [
          { address: 0x02, direction: 'OUT', transfer_type: 'Bulk', max_packet_size: 512 },
          { address: 0x81, direction: 'IN', transfer_type: 'Bulk', max_packet_size: 512 },
        ],
      },
    ],
  },
  {
    id: 'sim://graphtec-fc9000-75',
    vid: 0x0b4d,
    pid: 0x1135,
    manufacturer: 'Graphtec Corporation (SIM)',
    product: 'Graphtec FC9000-75',
    serial: 'SIM-FC9000-001',
    matched_machine_id: 'graphtec-fc9000-75',
    simulated: true,
    bus_id: 'sim-bus-0',
    device_address: 3,
    interfaces: [
      {
        number: 0,
        alternate: 0,
        class: 0x07,
        subclass: 0x01,
        protocol: 0x02,
        name: 'Printer Bidirectional (SIM)',
        endpoints: [
          { address: 0x02, direction: 'OUT', transfer_type: 'Bulk', max_packet_size: 512 },
          { address: 0x81, direction: 'IN', transfer_type: 'Bulk', max_packet_size: 512 },
        ],
      },
    ],
  },
];

const BROWSER_MOCK_OTHER: UsbDeviceInfo = {
  id: 'sim://other-hub',
  vid: 0x1234,
  pid: 0x5678,
  manufacturer: 'Generic USB (SIM)',
  product: 'USB Debug Hub',
  serial: 'SIM-HUB-000',
  matched_machine_id: null,
  simulated: true,
  bus_id: 'sim-bus-0',
  device_address: 9,
  interfaces: [],
};

class UsbController {
  readonly isDesktop = typeof window !== 'undefined' && isTauri();
  simulate = $state(readBool(SIM_KEY, !this.isDesktop));
  debugMode = $state(readBool(DEBUG_KEY, false));
  includeAll = $state(false);
  devices = $state.raw<UsbDeviceInfo[]>([]);
  selectedId = $state<string | null>(null);
  status = $state<UsbStatus>('disconnected');
  error = $state<UsbError | null>(null);
  busy = $state(false);
  progress = $state<SendProgress | null>(null);
  lastProbe = $state<ProbeResult | null>(null);
  lastRaw = $state<RawExchangeResult | null>(null);
  traces = $state.raw<TraceEntry[]>([]);
  options = $state<TransportOptions>({
    chunk_size: 4096,
    chunk_delay_ms: 0,
    read_timeout_ms: 1500,
    write_timeout_ms: 5000,
    interface_override: null,
    ep_out_override: null,
    ep_in_override: null,
  });

  #traceSeq = 0;
  #refreshSeq = 0;
  #startTs = Date.now();
  #browserCancel = false;
  #browserCaptured: number[] = [];

  get selectedDevice(): UsbDeviceInfo | null {
    return this.devices.find((d) => d.id === this.selectedId) ?? null;
  }

  setSimulate(on: boolean) {
    this.simulate = on;
    writeBool(SIM_KEY, on);
    this.lastProbe = null;
    this.error = null;
    void this.refresh();
  }

  setDebugMode(on: boolean) {
    this.debugMode = on;
    writeBool(DEBUG_KEY, on);
  }

  setIncludeAll(on: boolean) {
    this.includeAll = on;
    void this.refresh();
  }

  updateOptions(patch: Partial<TransportOptions>) {
    this.options = { ...this.options, ...patch };
  }

  #appendTraces(entries: TraceEntry[]) {
    if (!entries.length) return;
    this.traces = [...this.traces, ...entries].slice(-500);
  }

  #pushLocalTrace(direction: TraceEntry['direction'], bytes: number[], note: string) {
    this.#appendTraces([
      {
        seq: ++this.#traceSeq,
        elapsed_ms: Date.now() - this.#startTs,
        direction,
        byte_count: bytes.length,
        ascii: bytesToAscii(bytes),
        hex: bytesToHex(bytes),
        note,
      },
    ]);
  }

  async refresh() {
    this.error = null;
    if (!this.isDesktop && !this.simulate) {
      this.devices = [];
      this.selectedId = null;
      this.status = 'disconnected';
      return;
    }
    const seq = ++this.#refreshSeq;
    this.busy = true;
    try {
      let list: UsbDeviceInfo[];
      if (this.isDesktop) {
        list = await invoke<UsbDeviceInfo[]>('usb_list_devices', {
          simulate: this.simulate,
          includeAll: this.debugMode && this.includeAll,
        });
      } else {
        list = this.debugMode && this.includeAll ? [...BROWSER_MOCK_DEVICES, BROWSER_MOCK_OTHER] : [...BROWSER_MOCK_DEVICES];
      }
      if (seq !== this.#refreshSeq) return;
      this.devices = list;
      const preferred =
        this.devices.find((d) => d.id === this.selectedId) ??
        this.devices.find((d) => d.matched_machine_id === engine.machine?.id) ??
        this.devices[0] ??
        null;
      this.selectedId = preferred?.id ?? null;
      this.status = preferred ? 'ready' : 'disconnected';
    } catch (e) {
      if (seq !== this.#refreshSeq) return;
      this.error = normalizeError(e);
      this.status = 'error';
    } finally {
      if (seq === this.#refreshSeq) this.busy = false;
    }
  }

  #browserMockReply(device: UsbDeviceInfo, payload: number[]): number[] {
    const ascii = bytesToAscii(payload);
    if (payload.length === 2 && payload[0] === 0x1b && payload[1] === 0x05) {
      return [0x30, 0x03];
    }
    if (ascii.startsWith('FG')) {
      const fw =
        device.matched_machine_id === 'silhouette-cameo-3'
          ? 'CAMEO3 V1.60 (SIM)'
          : device.matched_machine_id === 'graphtec-fc9000-75'
            ? 'FC9000 V2.40 (SIM)'
            : 'FC8600 V3.10 (SIM)';
      return [...Array.from(fw, (c) => c.charCodeAt(0)), 0x03];
    }
    if (ascii.startsWith('TB71')) {
      return [...Array.from('0,0', (c) => c.charCodeAt(0)), 0x03];
    }
    return [];
  }

  async probe(): Promise<ProbeResult | null> {
    const dev = this.selectedDevice;
    if (!dev) {
      this.error = { code: 'usb.not_found', detail: 'No device selected' };
      return null;
    }
    this.busy = true;
    this.error = null;
    try {
      if (this.isDesktop) {
        const res = await invoke<ProbeResult>('usb_probe_device', {
          deviceId: dev.id,
          simulate: this.simulate,
          opts: $state.snapshot(this.options),
        });
        this.lastProbe = res;
        this.#appendTraces(res.traces);
        this.status = 'ready';
        return res;
      }
      const statusBytes = this.#browserMockReply(dev, [0x1b, 0x05]);
      const fwBytes = this.#browserMockReply(dev, [0x46, 0x47, 0x03]);
      const calBytes = this.#browserMockReply(dev, [0x54, 0x42, 0x37, 0x31, 0x03]);
      this.#pushLocalTrace('TX', [0x1b, 0x05], 'probe.status');
      this.#pushLocalTrace('RX', statusBytes, 'probe.status');
      this.#pushLocalTrace('TX', [0x46, 0x47, 0x03], 'probe.firmware');
      this.#pushLocalTrace('RX', fwBytes, 'probe.firmware');
      const res: ProbeResult = {
        device: dev,
        status_raw: bytesToAscii(statusBytes),
        status_hex: bytesToHex(statusBytes),
        firmware: bytesToAscii(fwBytes),
        calibration: bytesToAscii(calBytes),
        traces: [],
      };
      this.lastProbe = res;
      this.status = 'ready';
      return res;
    } catch (e) {
      this.error = normalizeError(e);
      this.status = 'error';
      this.#pushLocalTrace('ERR', [], `${this.error.code}: ${this.error.detail}`);
      return null;
    } finally {
      this.busy = false;
    }
  }

  async sendRaw(payload: number[], readReply: boolean): Promise<RawExchangeResult | null> {
    const dev = this.selectedDevice;
    if (!dev) {
      this.error = { code: 'usb.not_found', detail: 'No device selected' };
      return null;
    }
    this.busy = true;
    this.error = null;
    try {
      if (this.isDesktop) {
        const res = await invoke<RawExchangeResult>('usb_send_raw', {
          deviceId: dev.id,
          payload,
          readReply,
          simulate: this.simulate,
          opts: $state.snapshot(this.options),
        });
        this.lastRaw = res;
        this.#appendTraces(res.traces);
        return res;
      }
      this.#pushLocalTrace('TX', payload, 'raw');
      const reply = readReply ? this.#browserMockReply(dev, payload) : [];
      if (reply.length) this.#pushLocalTrace('RX', reply, 'raw');
      const res: RawExchangeResult = {
        sent_bytes: payload.length,
        response_bytes: reply,
        response_ascii: bytesToAscii(reply),
        response_hex: bytesToHex(reply),
        traces: [],
      };
      this.lastRaw = res;
      return res;
    } catch (e) {
      this.error = normalizeError(e);
      this.status = 'error';
      this.#pushLocalTrace('ERR', [], `${this.error.code}: ${this.error.detail}`);
      return null;
    } finally {
      this.busy = false;
    }
  }

  async sendBytes(payload: number[]): Promise<SendSummary | null> {
    const dev = this.selectedDevice;
    if (!dev) {
      this.error = { code: 'usb.not_found', detail: 'No device selected' };
      return null;
    }
    if (!this.isDesktop && !this.simulate) {
      this.error = { code: 'usb.desktop_required', detail: 'Launch FabCut desktop (npm run tauri:dev) for direct USB.' };
      this.status = 'error';
      return null;
    }

    this.busy = true;
    this.error = null;
    this.status = 'sending';
    this.progress = {
      sent_bytes: 0,
      total_bytes: payload.length,
      percent: 0,
      chunk_index: 0,
      total_chunks: Math.max(1, Math.ceil(payload.length / Math.max(1, this.options.chunk_size))),
      state: 'sending',
      error: null,
    };

    try {
      if (this.isDesktop) {
        const channel = new Channel<SendProgress>();
        channel.onmessage = (msg) => {
          this.progress = msg;
        };
        const opts: TransportOptions = {
          ...$state.snapshot(this.options),
          // En simulateur, léger délai par défaut pour rendre la barre de progression et l'annulation observables.
          chunk_delay_ms: this.simulate && this.options.chunk_delay_ms === 0 ? 25 : this.options.chunk_delay_ms,
        };
        const summary = await invoke<SendSummary>('usb_send_job', {
          deviceId: dev.id,
          payload,
          simulate: this.simulate,
          opts,
          onProgress: channel,
        });
        this.#appendTraces(summary.traces);
        this.status = summary.cancelled ? 'cancelled' : 'ready';
        return summary;
      }

      // Simulateur local dans le navigateur.
      this.#browserCancel = false;
      this.#browserCaptured = [];
      const started = Date.now();
      const chunkSize = Math.max(1, this.options.chunk_size);
      const delay = this.options.chunk_delay_ms > 0 ? this.options.chunk_delay_ms : 25;
      const totalChunks = Math.max(1, Math.ceil(payload.length / chunkSize));
      let sent = 0;
      let chunksSent = 0;
      for (let i = 0; i < payload.length; i += chunkSize) {
        if (this.#browserCancel) {
          this.#pushLocalTrace('TX', [0x1b, 0x04], 'cancel.abort');
          this.progress = {
            sent_bytes: sent,
            total_bytes: payload.length,
            percent: payload.length ? (sent / payload.length) * 100 : 100,
            chunk_index: chunksSent,
            total_chunks: totalChunks,
            state: 'cancelled',
            error: null,
          };
          this.status = 'cancelled';
          return { sent_bytes: sent, total_bytes: payload.length, chunks_sent: chunksSent, cancelled: true, duration_ms: Date.now() - started, traces: [] };
        }
        const chunk = payload.slice(i, i + chunkSize);
        this.#browserCaptured.push(...chunk);
        sent += chunk.length;
        chunksSent += 1;
        this.#pushLocalTrace('TX', chunk.slice(0, 64), `chunk ${chunksSent}/${totalChunks} (${chunk.length} B)`);
        this.progress = {
          sent_bytes: sent,
          total_bytes: payload.length,
          percent: payload.length ? (sent / payload.length) * 100 : 100,
          chunk_index: chunksSent,
          total_chunks: totalChunks,
          state: sent >= payload.length ? 'done' : 'sending',
          error: null,
        };
        await new Promise((r) => setTimeout(r, delay));
      }
      this.status = 'ready';
      return { sent_bytes: sent, total_bytes: payload.length, chunks_sent: chunksSent, cancelled: false, duration_ms: Date.now() - started, traces: [] };
    } catch (e) {
      const err = normalizeError(e);
      this.error = err;
      this.status = err.code === 'usb.cancelled' ? 'cancelled' : 'error';
      if (this.isDesktop) {
        const backendTraces = await invoke<TraceEntry[]>('usb_get_traces').catch(() => null);
        if (backendTraces) this.traces = backendTraces.slice(-500);
        else this.#pushLocalTrace('ERR', [], `${err.code}: ${err.detail}`);
      } else {
        this.#pushLocalTrace('ERR', [], `${err.code}: ${err.detail}`);
      }
      return null;
    } finally {
      this.busy = false;
    }
  }

  async cancel() {
    if (this.isDesktop) {
      await invoke<boolean>('usb_cancel_job').catch(() => false);
    } else {
      this.#browserCancel = true;
    }
  }

  async clearTraces() {
    this.traces = [];
    if (this.isDesktop) {
      await invoke('usb_clear_traces').catch(() => undefined);
    }
  }

  async exportDebugReport() {
    let capturedBytes: number[] = this.#browserCaptured;
    if (this.isDesktop && this.simulate) {
      capturedBytes = await invoke<number[]>('usb_mock_captured_bytes').catch(() => []);
    }
    const report = {
      app: 'FabCut',
      engine_version: engine.version ?? null,
      timestamp: new Date().toISOString(),
      runtime: this.isDesktop ? 'tauri-desktop' : 'web-browser',
      simulate: this.simulate,
      debug_mode: this.debugMode,
      include_all_usb: this.includeAll,
      transport_options: $state.snapshot(this.options),
      active_machine: engine.machine ? $state.snapshot(engine.machine) : null,
      cut_params: cutting.params ? $state.snapshot(cutting.params) : null,
      axis_mapping_override: cutting.axisMapping ? $state.snapshot(cutting.axisMapping) : null,
      selected_device_id: this.selectedId,
      devices: $state.snapshot(this.devices),
      last_probe: this.lastProbe ? $state.snapshot(this.lastProbe) : null,
      last_raw: this.lastRaw ? $state.snapshot(this.lastRaw) : null,
      last_error: this.error ? $state.snapshot(this.error) : null,
      gpgl: cutting.result
        ? {
            dialect: cutting.result.gpgl.dialect,
            axis_mapping: cutting.result.gpgl.axis_mapping,
            command_count: cutting.result.gpgl.command_count,
            byte_count: cutting.result.gpgl.byte_count,
            preview_lines: cutting.result.gpgl.preview_lines.slice(0, 200),
          }
        : null,
      mock_captured_byte_count: capturedBytes.length,
      traces: $state.snapshot(this.traces),
    };
    const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
    downloadBlob(JSON.stringify(report, null, 2), `fabcut-usb-debug-${stamp}.json`, 'application/json');
  }
}

export const usb = new UsbController();
