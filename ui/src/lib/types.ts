// Types des données du moteur (JSON de `fabcut-wasm`).

export type Unit = 'mm' | 'cm' | 'm' | 'in' | 'ft' | 'px' | 'pt' | 'pc';
export type Kind = 'line' | 'arc' | 'circle' | 'ellipse' | 'polyline' | 'rect' | 'spline' | 'path';

export type ImportWarning =
  | { code: 'import.no_closed_contour' }
  | { code: 'import.larger_than_bed'; width: number; height: number }
  | { code: 'import.ignored'; count: number };

/** L'état d'un dessin lu dans un fichier (mm, Y vers le haut). */
export interface Report {
  format: 'svg' | 'dxf';
  unit: Unit;
  detected: Unit;
  source: 'file' | 'assumed';
  width: number;
  height: number;
  bbox: [number, number, number, number];
  counts: Partial<Record<Kind, number>>;
  closed: number;
  open: number;
  cleanup: { open: number; duplicates: number; gaps: number; tiny: number };
  markers: { kind: 'gap' | 'duplicate' | 'tiny'; x: number; y: number }[];
  warnings: ImportWarning[];
  ignored: Record<string, number>;
  traces: { open: boolean; pts: number[] }[];
  /** Pièces proposées « Ne pas couper » d'après le fichier (pointillés, calques de construction). */
  construction: number;
  /** Ce que « Nettoyer à l'import » a corrigé. */
  cleaned?: CleanCounts;
}

/** Refus d'un fichier, par code stable du moteur. */
export interface ImportFailure {
  error: 'import.unknown_format' | 'import.unreadable' | 'import.binary_dxf' | 'import.empty';
}

export type PlaceWarning = { code: 'place.overflow'; x: number; y: number } | { code: 'place.distorted' };

/** Un dessin transformé, sur le plateau (mm). */
export interface Placement {
  bbox: [number, number, number, number];
  width: number;
  height: number;
  warnings: PlaceWarning[];
}

/** Réglages du nettoyage ; seuils en mm du plateau. */
export interface CleanOptions {
  duplicates: boolean;
  overlaps: boolean;
  tiny: boolean;
  tiny_size: number;
  join: boolean;
  join_gap: number;
  simplify: boolean;
  arcs: boolean;
  arc_tol: number;
}

export interface CleanCounts {
  duplicates: number;
  overlaps: number;
  tiny: number;
  joins: number;
  simplified: number;
  arcs: number;
}

/** Un défaut situé dans la géométrie d'origine ; `gap` : écart d'une extrémité qui restera libre. */
export interface Defect {
  kind: 'duplicate' | 'overlap' | 'tiny' | 'gap' | 'open';
  x: number;
  y: number;
  gap?: number;
}

export type Dialect = 'gpgl-silhouette' | 'gpgl-graphtec';
export type FeedEdge = 'top' | 'bottom';

export interface IntRange {
  min: number;
  max: number;
}

export interface UsbId {
  vid: number;
  pid?: number;
  product_match: string;
}

export interface MachineCapabilities {
  speed: IntRange;
  force: IntRange;
  blade_depth?: IntRange;
  tools: number;
  passes_max: number;
  step_mm: number;
  dialect: Dialect;
}

export interface MediaSpec {
  id: string;
  width_min: number;
  width_max: number;
  default_width: number;
  height_min: number;
  height_max: number;
  default_height: number;
  width_adjustable: boolean;
  height_adjustable: boolean;
}

export interface MachineSpec {
  id: string;
  name: string;
  usb: UsbId;
  capabilities: MachineCapabilities;
  feed_edge: FeedEdge;
  media: MediaSpec[];
  default_media: string;
}

export interface BedConfig {
  machine_id: string;
  media_id: string;
  width: number;
  height: number;
}

/** Surface de travail active validée, en mm, origine en bas à gauche. */
export interface Machine {
  id: string;
  name: string;
  media: string;
  width: number;
  height: number;
  capabilities: MachineCapabilities;
  feed_edge: FeedEdge;
  usb: UsbId;
}

export type MachineErrorCode = 'machine.unknown' | 'machine.media_unsupported' | 'machine.size_out_of_range' | 'machine.invalid_config';

export type OffsetMode = 'hardware' | 'software' | 'none';

export interface CutParams {
  speed: number;
  force: number;
  passes: number;
  overcut_mm: number;
  blade_offset_mm: number;
  offset_mode: OffsetMode;
  blade_depth?: number;
  tool: number;
}

export interface MaterialPreset {
  id: string;
  machine_id: string;
  params: CutParams;
}

export interface AxisMapping {
  swap_axes: boolean;
  invert_x: boolean;
  invert_y: boolean;
}

export interface CutPath {
  closed: boolean;
  depth: number;
  pass: number;
  pts: number[];
}

export interface TravelMove {
  from: [number, number];
  to: [number, number];
}

export interface ToolpathStats {
  contours: number;
  passes: number;
  lifts: number;
  cut_length_mm: number;
  travel_length_mm: number;
  estimated_seconds: number;
}

export type ToolpathWarning =
  | { code: 'toolpath.open_contours'; count: number }
  | { code: 'toolpath.tiny_segments'; count: number }
  | { code: 'toolpath.skipped_construction'; count: number };

export interface Toolpath {
  paths: CutPath[];
  travels: TravelMove[];
  stats: ToolpathStats;
  warnings: ToolpathWarning[];
}

export interface GpglOutput {
  bytes: number[];
  preview_lines: string[];
  command_count: number;
  byte_count: number;
  dialect: Dialect;
  axis_mapping: AxisMapping;
}

export interface CutJobResult {
  toolpath: Toolpath;
  gpgl: GpglOutput;
}

export type CutErrorCode =
  | 'cut.speed_out_of_range'
  | 'cut.force_out_of_range'
  | 'cut.passes_out_of_range'
  | 'cut.blade_depth_out_of_range'
  | 'cut.offset_out_of_range'
  | 'cut.overcut_out_of_range'
  | 'cut.tool_unsupported'
  | 'cut.invalid_params'
  | 'toolpath.empty'
  | 'toolpath.outside_bed'
  | 'toolpath.invalid_items'
  | 'gpgl.invalid_mapping'
  | 'place.unknown';

export interface CleanPreview {
  counts: CleanCounts;
  closed: number;
  open: number;
  defects: Defect[];
}

export interface EndpointDetail {
  address: number;
  direction: string;
  transfer_type: string;
  max_packet_size: number;
}

export interface InterfaceDetail {
  number: number;
  alternate: number;
  class: number;
  subclass: number;
  protocol: number;
  name?: string | null;
  endpoints: EndpointDetail[];
}

export interface UsbDeviceInfo {
  id: string;
  vid: number;
  pid: number;
  manufacturer?: string | null;
  product?: string | null;
  serial?: string | null;
  matched_machine_id?: string | null;
  simulated: boolean;
  bus_id: string;
  device_address: number;
  interfaces: InterfaceDetail[];
}

export interface UsbError {
  code: string;
  detail: string;
}

export interface TransportOptions {
  chunk_size: number;
  chunk_delay_ms: number;
  read_timeout_ms: number;
  write_timeout_ms: number;
  interface_override?: number | null;
  ep_out_override?: number | null;
  ep_in_override?: number | null;
}

export interface TraceEntry {
  seq: number;
  elapsed_ms: number;
  direction: 'TX' | 'RX' | 'INFO' | 'ERR' | string;
  byte_count: number;
  ascii: string;
  hex: string;
  note: string;
}

export interface ProbeResult {
  device: UsbDeviceInfo;
  status_raw?: string | null;
  status_hex?: string | null;
  firmware?: string | null;
  calibration?: string | null;
  traces: TraceEntry[];
}

export interface RawExchangeResult {
  sent_bytes: number;
  response_bytes: number[];
  response_ascii: string;
  response_hex: string;
  traces: TraceEntry[];
}

export interface SendProgress {
  sent_bytes: number;
  total_bytes: number;
  percent: number;
  chunk_index: number;
  total_chunks: number;
  state: 'sending' | 'done' | 'cancelled' | 'error' | string;
  error?: UsbError | null;
}

export interface SendSummary {
  sent_bytes: number;
  total_bytes: number;
  chunks_sent: number;
  cancelled: boolean;
  duration_ms: number;
  traces: TraceEntry[];
}
