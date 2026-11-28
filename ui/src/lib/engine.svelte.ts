// Client du moteur (Web Worker) : état de chargement, version, catalogue et
// machine active, lus par la barre d'état, l'espace de travail et l'inspecteur ;
// les appels passent par des promesses.

import { storageKey } from './app';
import type {
  AxisMapping,
  BedConfig,
  CleanCounts,
  CleanOptions,
  CleanPreview,
  CutErrorCode,
  CutJobResult,
  CutParams,
  ImportFailure,
  Machine,
  MachineErrorCode,
  MachineSpec,
  MaterialPreset,
  Placement,
  Report,
  Unit,
} from './types';
import type { M } from './affine';

export type { Machine, MachineSpec, BedConfig };

type Pending = { resolve: (v: any) => void; reject: (e: Error) => void };

const MACHINE_KEY = storageKey('machine.v1');

function readSavedConfig(): BedConfig | null {
  try {
    const raw = localStorage.getItem(MACHINE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    if (
      parsed &&
      typeof parsed.machine_id === 'string' &&
      typeof parsed.media_id === 'string' &&
      typeof parsed.width === 'number' &&
      typeof parsed.height === 'number'
    ) {
      return parsed as BedConfig;
    }
  } catch {
    /* stockage indisponible ou corrompu */
  }
  return null;
}

function saveConfig(cfg: BedConfig) {
  try {
    localStorage.setItem(MACHINE_KEY, JSON.stringify(cfg));
  } catch {
    /* ignoré */
  }
}

class Engine {
  state = $state<'loading' | 'ready' | 'failed'>('loading');
  version = $state<string | undefined>();
  machines = $state.raw<MachineSpec[]>([]);
  machine = $state<Machine | null>(null);
  machineError = $state<MachineErrorCode | null>(null);
  #worker: Worker | null = null;
  #seq = 0;
  #pending = new Map<number, Pending>();
  #machineListeners = new Set<() => void>();

  constructor() {
    if (typeof Worker === 'undefined') return;
    const worker = new Worker(new URL('./engine.worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = (ev) => {
      const msg = ev.data;
      if (msg.kind === 'ready') {
        this.version = msg.version;
        this.machines = msg.machines;
        this.machine = msg.machine;
        this.state = 'ready';
        const saved = readSavedConfig();
        if (saved) void this.setMachine(saved);
      } else if (msg.kind === 'failed') {
        console.error(msg.error);
        this.state = 'failed';
      } else if (msg.kind === 'result') {
        const p = this.#pending.get(msg.id);
        this.#pending.delete(msg.id);
        if (msg.ok) p?.resolve(msg.value);
        else p?.reject(new Error(msg.error));
      }
    };
    worker.onerror = (ev) => {
      console.error(ev.message);
      this.state = 'failed';
    };
    this.#worker = worker;
  }

  onMachineChange(fn: () => void): () => void {
    this.#machineListeners.add(fn);
    return () => this.#machineListeners.delete(fn);
  }

  #call<T>(msg: Record<string, unknown>): Promise<T> {
    const id = ++this.#seq;
    return new Promise((resolve, reject) => {
      if (!this.#worker) return reject(new Error('engine.unavailable'));
      this.#pending.set(id, { resolve, reject });
      this.#worker.postMessage({ ...msg, id });
    });
  }

  /** Valide et applique la machine et le support actifs dans le moteur. */
  async setMachine(config: BedConfig): Promise<Machine | { error: MachineErrorCode }> {
    const res = await this.#call<Machine | { error: MachineErrorCode }>({
      kind: 'set_machine',
      config: JSON.stringify(config),
    });
    if ('error' in res) {
      this.machineError = res.error;
      return res;
    }
    this.machineError = null;
    this.machine = res;
    saveConfig({ machine_id: res.id, media_id: res.media, width: res.width, height: res.height });
    for (const fn of this.#machineListeners) fn();
    return res;
  }

  /** L'état d'un dessin SVG ou DXF ; `unit` absente : celle du fichier ; `clean` : nettoyé à l'import. */
  inspect(text: string, unit?: Unit, clean?: CleanOptions): Promise<Report | ImportFailure> {
    return this.#call({ kind: 'inspect', text, unit: unit ?? '', clean: clean ? JSON.stringify(clean) : '' });
  }

  /** Garde la géométrie d'origine sous `geo` ; rend ses points d'accrochage. */
  load(geo: number, text: string, unit: Unit, clean?: CleanOptions): Promise<{ snaps: number[] } | ImportFailure> {
    return this.#call({ kind: 'load', geo, text, unit, clean: clean ? JSON.stringify(clean) : '' });
  }

  /** La géométrie `geo` transformée par `matrix`, depuis l'origine. */
  place(geo: number, matrix: M): Promise<Placement | { error: string }> {
    return this.#call({ kind: 'place', geo, matrix });
  }

  /** Ce que ferait le nettoyage de `geo` à l'échelle `k` (mm du plateau par mm d'origine). */
  cleanPreview(geo: number, opts: CleanOptions, k: number): Promise<CleanPreview | { error: string }> {
    return this.#call({ kind: 'preview', geo, opts: JSON.stringify(opts), k });
  }

  /** Nettoie `geo` et range le résultat sous `next` (l'ancienne géométrie reste, pour annuler). */
  cleanApply(geo: number, opts: CleanOptions, k: number, next: number): Promise<{ report: Report; snaps: number[]; counts: CleanCounts } | { error: string }> {
    return this.#call({ kind: 'clean', geo, opts: JSON.stringify(opts), k, next });
  }

  /** Préréglages matières de la machine active. */
  cutPresets(): Promise<MaterialPreset[]> {
    return this.#call({ kind: 'cut_presets' });
  }

  /** Génère le parcours d'outil et le flux GPGL pour les dessins posés. */
  generateToolpath(
    items: { geo: number; matrix: M }[],
    params: CutParams,
    mapping?: AxisMapping | null,
  ): Promise<CutJobResult | { error: CutErrorCode }> {
    return this.#call({
      kind: 'generate_toolpath',
      items: JSON.stringify(items),
      params: JSON.stringify(params),
      mapping: mapping ? JSON.stringify(mapping) : '',
    });
  }

  /** Génère le parcours et le flux GPGL du motif de test 10 × 10 mm. */
  generateTestCut(params: CutParams, mapping?: AxisMapping | null): Promise<CutJobResult | { error: CutErrorCode }> {
    return this.#call({
      kind: 'generate_test_cut',
      params: JSON.stringify(params),
      mapping: mapping ? JSON.stringify(mapping) : '',
    });
  }
}

export const engine = new Engine();
