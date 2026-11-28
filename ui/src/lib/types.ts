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
  usb: UsbId;
}

export type MachineErrorCode = 'machine.unknown' | 'machine.media_unsupported' | 'machine.size_out_of_range' | 'machine.invalid_config';

export interface CleanPreview {
  counts: CleanCounts;
  closed: number;
  open: number;
  defects: Defect[];
}
