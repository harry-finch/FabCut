<script lang="ts">
  // Panneau Découpe (outil K) : préréglages matières, paramètres machine validés
  // sans correction silencieuse, simulation du parcours et export GPGL.
  import { Download, Pause, Play, RotateCcw, TestTube2 } from '@lucide/svelte';
  import Section from './Section.svelte';
  import NumField from './NumField.svelte';
  import Segmented from './Segmented.svelte';
  import Disclosure from './Disclosure.svelte';
  import Alerts, { type Alert } from './Alerts.svelte';
  import { cutting } from '../lib/cutting.svelte';
  import { doc } from '../lib/document.svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { fmtLen, num, pct } from '../lib/format';
  import { t, type Key } from '../lib/i18n.svelte';
  import type { CutErrorCode, OffsetMode } from '../lib/types';

  const machine = $derived(engine.machine);
  const caps = $derived(machine?.capabilities ?? null);
  const params = $derived(cutting.params);
  const result = $derived(cutting.result);

  $effect(() => {
    void engine.machine;
    void cutting.syncMachine(engine.machine);
  });

  $effect(() => {
    void [engine.machine, doc.drawings, cutting.params, cutting.axisMapping];
    void cutting.refresh();
  });

  function errMessage(code: CutErrorCode): string {
    const short = code.replace(/^(cut|toolpath|gpgl|place)\./, '');
    return t(`cut.errors.${short}` as Key, {
      speedMin: caps?.speed.min ?? 1,
      speedMax: caps?.speed.max ?? 10,
      forceMin: caps?.force.min ?? 1,
      forceMax: caps?.force.max ?? 33,
      depthMin: caps?.blade_depth?.min ?? 0,
      depthMax: caps?.blade_depth?.max ?? 10,
      passesMax: caps?.passes_max ?? 5,
      tools: caps?.tools ?? 1,
    });
  }

  const alerts = $derived<Alert[]>([
    ...(cutting.error ? [{ code: cutting.error, severity: 'error' as const, message: errMessage(cutting.error) }] : []),
    ...(result?.toolpath.warnings ?? []).map((w): Alert => {
      if (w.code === 'toolpath.open_contours') return { code: w.code, severity: 'warning', message: t('cut.warnings.openContours', { n: w.count }) };
      if (w.code === 'toolpath.tiny_segments') return { code: w.code, severity: 'info', message: t('cut.warnings.tinySegments', { n: w.count }) };
      return { code: w.code, severity: 'info', message: t('cut.warnings.skippedConstruction', { n: w.count }) };
    }),
  ]);

  function fmtDuration(sec: number): string {
    if (sec < 60) return t('cut.seconds', { s: num(Math.round(sec)) });
    const m = Math.floor(sec / 60);
    const s = Math.round(sec % 60);
    return t('cut.minutesSeconds', { m, s });
  }

  async function onExportTest() {
    const err = await cutting.exportTestCutGpgl();
    if (err) ui.toast(errMessage(err));
    else ui.toast(t('cut.exportedTest'));
  }

  function onExportJob() {
    if (cutting.exportGpgl()) ui.toast(t('cut.exported'));
  }
</script>

<Section id="cut" title={t('cut.title')}>
  {#if machine && caps && params}
    <label class="row">
      <span class="label">{t('cut.preset')}</span>
      <select
        class="input select"
        aria-label={t('cut.preset')}
        value={cutting.matchedPresetId ?? '__custom__'}
        onchange={(e) => {
          const v = (e.currentTarget as HTMLSelectElement).value;
          if (v !== '__custom__') cutting.applyPreset(v);
        }}
      >
        {#each cutting.presets as pr (pr.id)}
          <option value={pr.id}>{t(`cut.presets.${pr.id}` as Key)}</option>
        {/each}
        {#if !cutting.matchedPresetId}
          <option value="__custom__">{t('cut.custom')}</option>
        {/if}
      </select>
    </label>
    <p class="hint">{t('cut.presetHint')}</p>

    <NumField
      label={t('cut.speed')}
      value={params.speed}
      kind="count"
      step={1}
      invalid={cutting.error === 'cut.speed_out_of_range'}
      hint={t('cut.rangeInt', { min: caps.speed.min, max: caps.speed.max })}
      onchange={(v) => cutting.update({ speed: Math.round(v) })}
    />

    <NumField
      label={t('cut.force')}
      value={params.force}
      kind="count"
      step={1}
      invalid={cutting.error === 'cut.force_out_of_range'}
      hint={t('cut.rangeInt', { min: caps.force.min, max: caps.force.max })}
      onchange={(v) => cutting.update({ force: Math.round(v) })}
    />

    {#if caps.blade_depth}
      <NumField
        label={t('cut.bladeDepth')}
        value={params.blade_depth ?? caps.blade_depth.min}
        kind="count"
        step={1}
        invalid={cutting.error === 'cut.blade_depth_out_of_range'}
        hint={t('cut.bladeDepthHint', { min: caps.blade_depth.min, max: caps.blade_depth.max })}
        onchange={(v) => cutting.update({ blade_depth: Math.round(v) })}
      />
    {/if}

    <NumField
      label={t('cut.passes')}
      value={params.passes}
      kind="count"
      step={1}
      invalid={cutting.error === 'cut.passes_out_of_range'}
      hint={t('cut.rangeInt', { min: 1, max: caps.passes_max })}
      onchange={(v) => cutting.update({ passes: Math.round(v) })}
    />

    <Disclosure id="cut-advanced" label={t('cut.advanced')}>
      <div class="stack">
        <NumField
          label={t('cut.overcut')}
          value={params.overcut_mm}
          kind="length"
          step={0.1}
          decimals={2}
          invalid={cutting.error === 'cut.overcut_out_of_range'}
          hint={t('cut.overcutHint')}
          onchange={(v) => cutting.update({ overcut_mm: v })}
        />

        <NumField
          label={t('cut.bladeOffset')}
          value={params.blade_offset_mm}
          kind="length"
          step={0.05}
          decimals={2}
          invalid={cutting.error === 'cut.offset_out_of_range'}
          hint={t('cut.bladeOffsetHint')}
          onchange={(v) => cutting.update({ blade_offset_mm: v })}
        />

        <div class="group">
          <span class="label">{t('cut.offsetMode')}</span>
          <Segmented
            label={t('cut.offsetMode')}
            value={params.offset_mode}
            onchange={(v) => cutting.update({ offset_mode: v as OffsetMode })}
            options={[
              { id: 'hardware', label: t('cut.offsetModes.hardware') },
              { id: 'software', label: t('cut.offsetModes.software') },
              { id: 'none', label: t('cut.offsetModes.none') },
            ]}
          />
        </div>

        {#if caps.tools > 1}
          <div class="group">
            <span class="label">{t('cut.tool')}</span>
            <Segmented
              label={t('cut.tool')}
              value={String(params.tool)}
              onchange={(v) => cutting.update({ tool: Number(v) })}
              options={Array.from({ length: caps.tools }, (_, i) => ({
                id: String(i + 1),
                label: t('cut.toolSlot', { n: i + 1 }),
              }))}
            />
          </div>
        {/if}
      </div>
    </Disclosure>

    {#if alerts.length}
      <Alerts {alerts} />
    {/if}

    {#if result}
      <div class="sim">
        <div class="sim-bar">
          <button
            class="btn icon"
            type="button"
            aria-label={cutting.simPlaying ? t('cut.simPause') : t('cut.simPlay')}
            onclick={() => (cutting.simPlaying ? cutting.pause() : cutting.play())}
          >
            {#if cutting.simPlaying}<Pause size={14} />{:else}<Play size={14} />{/if}
          </button>
          <input
            class="slider"
            type="range"
            min="0"
            max="1"
            step="0.005"
            aria-label={t('cut.simProgress')}
            value={cutting.simProgress}
            oninput={(e) => cutting.setSimProgress(Number((e.currentTarget as HTMLInputElement).value))}
          />
          <button class="btn quiet icon" type="button" aria-label={t('cut.simReset')} onclick={() => cutting.resetSim()}>
            <RotateCcw size={13} />
          </button>
          <span class="pct tabular">{pct(cutting.simProgress * 100)}</span>
        </div>
      </div>

      <dl class="props">
        <dt>{t('cut.stats.contours')}</dt>
        <dd class="tabular">{num(result.toolpath.stats.contours)}</dd>
        <dt>{t('cut.stats.lifts')}</dt>
        <dd class="tabular">{num(result.toolpath.stats.lifts)}</dd>
        <dt>{t('cut.stats.cutLen')}</dt>
        <dd class="tabular">{fmtLen(result.toolpath.stats.cut_length_mm, ui.units, 1)}</dd>
        <dt>{t('cut.stats.travelLen')}</dt>
        <dd class="tabular">{fmtLen(result.toolpath.stats.travel_length_mm, ui.units, 1)}</dd>
        <dt>{t('cut.stats.duration')}</dt>
        <dd class="tabular">{fmtDuration(result.toolpath.stats.estimated_seconds)}</dd>
        <dt>{t('cut.stats.gpgl')}</dt>
        <dd class="tabular">{t('cut.stats.gpglValue', { cmds: num(result.gpgl.command_count), bytes: num(result.gpgl.byte_count) })}</dd>
      </dl>

      <Disclosure id="cut-gpgl-preview" label={t('cut.gpglPreview')}>
        <pre class="code">{result.gpgl.preview_lines.slice(0, 24).join('\n')}{result.gpgl.preview_lines.length > 24 ? `\n… (+${result.gpgl.preview_lines.length - 24})` : ''}</pre>
      </Disclosure>
    {/if}

    <div class="actions">
      <button class="btn primary" type="button" disabled={!result || cutting.busy} onclick={onExportJob}>
        <Download size={14} /> {t('cut.exportGpgl')}
      </button>
      <button class="btn" type="button" disabled={cutting.busy} onclick={onExportTest}>
        <TestTube2 size={14} /> {t('cut.exportTest')}
      </button>
    </div>
  {/if}
</Section>

<style>
  .row {
    display: grid;
    grid-template-columns: 76px minmax(0, 1fr);
    align-items: center;
    gap: var(--s2);
  }

  .label {
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .select {
    width: 100%;
    cursor: pointer;
  }

  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .sim {
    padding: var(--s2) 0;
    border-top: 1px solid var(--divider);
    border-bottom: 1px solid var(--divider);
  }

  .sim-bar {
    display: flex;
    align-items: center;
    gap: var(--s1);
  }

  .slider {
    flex: 1;
    min-width: 0;
    accent-color: var(--accent);
  }

  .pct {
    width: 34px;
    text-align: right;
    color: var(--text-secondary);
    font-size: var(--fs-xs);
  }

  .props {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 5px var(--s2);
    margin: 0;
  }

  .props dt {
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .props dd {
    margin: 0;
    text-align: right;
  }

  .code {
    margin: 0;
    padding: var(--s2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-control);
    color: var(--text-secondary);
    font: 400 var(--fs-xs) / 1.45 var(--mono);
    overflow-x: auto;
    max-height: 150px;
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  .actions .btn {
    width: 100%;
  }
</style>
