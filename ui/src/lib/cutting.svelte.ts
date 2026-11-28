// État de la découpe : paramètres de coupe par machine, préréglages matières,
// génération du parcours d'outil + GPGL, simulation pas-à-pas et export .gpgl.

import { storageKey } from './app';
import { doc } from './document.svelte';
import { engine } from './engine.svelte';
import type { AxisMapping, CutErrorCode, CutJobResult, CutParams, Machine, MaterialPreset } from './types';

const PARAMS_KEY = (machineId: string) => storageKey(`cut.params.v1.${machineId}`);

function readSavedParams(machine: Machine): CutParams | null {
  try {
    const raw = localStorage.getItem(PARAMS_KEY(machine.id));
    if (!raw) return null;
    const p = JSON.parse(raw) as Partial<CutParams>;
    if (
      typeof p.speed === 'number' &&
      typeof p.force === 'number' &&
      typeof p.passes === 'number' &&
      typeof p.overcut_mm === 'number' &&
      typeof p.blade_offset_mm === 'number' &&
      typeof p.tool === 'number' &&
      (p.offset_mode === 'hardware' || p.offset_mode === 'software' || p.offset_mode === 'none')
    ) {
      const out: CutParams = {
        speed: p.speed,
        force: p.force,
        passes: p.passes,
        overcut_mm: p.overcut_mm,
        blade_offset_mm: p.blade_offset_mm,
        offset_mode: p.offset_mode,
        tool: p.tool,
      };
      if (machine.capabilities.blade_depth && typeof p.blade_depth === 'number') {
        out.blade_depth = p.blade_depth;
      }
      return out;
    }
  } catch {
    /* ignoré */
  }
  return null;
}

function saveParams(machineId: string, params: CutParams) {
  try {
    localStorage.setItem(PARAMS_KEY(machineId), JSON.stringify(params));
  } catch {
    /* ignoré */
  }
}

function sameParams(a: CutParams, b: CutParams): boolean {
  return (
    a.speed === b.speed &&
    a.force === b.force &&
    a.passes === b.passes &&
    Math.abs(a.overcut_mm - b.overcut_mm) < 1e-6 &&
    Math.abs(a.blade_offset_mm - b.blade_offset_mm) < 1e-6 &&
    a.offset_mode === b.offset_mode &&
    (a.blade_depth ?? null) === (b.blade_depth ?? null) &&
    a.tool === b.tool
  );
}

/** Déclenche le téléchargement d'un fichier binaire ou texte. */
export function downloadBlob(data: Uint8Array | string, filename: string, mime = 'application/octet-stream') {
  const part: BlobPart = typeof data === 'string' ? data : new Uint8Array(data);
  const blob = new Blob([part], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

class Cutting {
  presets = $state.raw<MaterialPreset[]>([]);
  params = $state<CutParams | null>(null);
  /** Surcharge éventuelle du repère GPGL (mode debug USB R-004 ; null = défaut machine). */
  axisMapping = $state<AxisMapping | null>(null);
  result = $state.raw<CutJobResult | null>(null);
  error = $state<CutErrorCode | null>(null);
  busy = $state(false);
  /** Avancement de la simulation pas-à-pas sur le plateau (`0` à `1`). */
  simProgress = $state(1);
  simPlaying = $state(false);

  #machineId: string | null = null;
  #seq = 0;
  #raf = 0;
  #lastTs = 0;

  get matchedPresetId(): string | null {
    const p = this.params;
    if (!p) return null;
    return this.presets.find((pr) => sameParams(pr.params, p))?.id ?? null;
  }

  /** Charge les préréglages et paramètres associés à la machine active. */
  async syncMachine(machine: Machine | null) {
    if (!machine) return;
    if (this.#machineId === machine.id && this.params) return;
    this.#machineId = machine.id;
    this.axisMapping = null;
    try {
      const presets = await engine.cutPresets();
      this.presets = presets;
      const saved = readSavedParams(machine);
      const fallback: CutParams = presets[0]?.params
        ? { ...presets[0].params }
        : {
            speed: machine.capabilities.speed.min,
            force: machine.capabilities.force.min,
            passes: 1,
            overcut_mm: 0,
            blade_offset_mm: 0,
            offset_mode: 'none',
            ...(machine.capabilities.blade_depth ? { blade_depth: machine.capabilities.blade_depth.min } : {}),
            tool: 1,
          };
      this.params = saved ?? fallback;
    } catch {
      this.presets = [];
    }
  }

  applyPreset(presetId: string) {
    const pr = this.presets.find((p) => p.id === presetId);
    const machine = engine.machine;
    if (!pr || !machine) return;
    this.params = { ...pr.params };
    saveParams(machine.id, this.params);
  }

  update(patch: Partial<CutParams>) {
    const machine = engine.machine;
    if (!this.params || !machine) return;
    const next: CutParams = { ...this.params, ...patch };
    if (!machine.capabilities.blade_depth) delete next.blade_depth;
    this.params = next;
    saveParams(machine.id, next);
  }

  setAxisMapping(mapping: AxisMapping | null) {
    this.axisMapping = mapping;
  }

  /** Recalcule le parcours d'outil et le flux GPGL pour tous les dessins posés. */
  async refresh() {
    const machine = engine.machine;
    if (!machine) return;
    if (this.#machineId !== machine.id || !this.params) {
      await this.syncMachine(machine);
    }
    const params = this.params;
    if (!params) return;
    const items = doc.drawings.map((d) => ({ geo: d.geo, matrix: d.matrix }));
    const seq = ++this.#seq;
    this.busy = true;
    try {
      const res = await engine.generateToolpath(items, $state.snapshot(params), this.axisMapping ? $state.snapshot(this.axisMapping) : null);
      if (seq !== this.#seq) return;
      if ('error' in res) {
        this.result = null;
        this.error = res.error;
      } else {
        this.result = res;
        this.error = null;
      }
    } catch {
      if (seq === this.#seq) {
        this.result = null;
        this.error = 'cut.invalid_params';
      }
    } finally {
      if (seq === this.#seq) this.busy = false;
    }
  }

  /** Génère le motif de test 10 × 10 mm avec les paramètres courants. */
  async buildTestCut(): Promise<CutJobResult | { error: CutErrorCode }> {
    const machine = engine.machine;
    if (!machine) return { error: 'cut.invalid_params' };
    if (this.#machineId !== machine.id || !this.params) {
      await this.syncMachine(machine);
    }
    if (!this.params) return { error: 'cut.invalid_params' };
    return engine.generateTestCut($state.snapshot(this.params), this.axisMapping ? $state.snapshot(this.axisMapping) : null);
  }

  exportGpgl(): boolean {
    if (!this.result || !engine.machine) return false;
    const base = doc.drawings[0]?.name.replace(/\.[^.]+$/, '') || 'fabcut';
    const filename = `${base}-${engine.machine.id}.gpgl`;
    downloadBlob(new Uint8Array(this.result.gpgl.bytes), filename);
    return true;
  }

  async exportTestCutGpgl(): Promise<CutErrorCode | null> {
    const res = await this.buildTestCut();
    if ('error' in res) return res.error;
    const id = engine.machine?.id ?? 'machine';
    downloadBlob(new Uint8Array(res.gpgl.bytes), `fabcut-test-10mm-${id}.gpgl`);
    return null;
  }

  play() {
    if (!this.result) return;
    if (this.simProgress >= 1) this.simProgress = 0;
    this.simPlaying = true;
    this.#lastTs = performance.now();
    const step = (ts: number) => {
      if (!this.simPlaying) return;
      const dt = Math.min(0.1, (ts - this.#lastTs) / 1000);
      this.#lastTs = ts;
      const dur = Math.max(2.5, Math.min(10, (this.result?.toolpath.stats.estimated_seconds ?? 4) * 0.5));
      this.simProgress = Math.min(1, this.simProgress + dt / dur);
      if (this.simProgress >= 1) {
        this.simPlaying = false;
        this.#raf = 0;
        return;
      }
      this.#raf = requestAnimationFrame(step);
    };
    this.#raf = requestAnimationFrame(step);
  }

  pause() {
    this.simPlaying = false;
    if (this.#raf) {
      cancelAnimationFrame(this.#raf);
      this.#raf = 0;
    }
  }

  setSimProgress(p: number) {
    this.pause();
    this.simProgress = Math.max(0, Math.min(1, p));
  }

  resetSim() {
    this.pause();
    this.simProgress = 1;
  }
}

export const cutting = new Cutting();
