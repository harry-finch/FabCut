<script lang="ts">
  // Panneau Pilotage USB (R-004) : découverte, simulateur, interrogation,
  // coupe de test 10 × 10 mm, envoi GPGL avec progression / arrêt, et mode
  // debug USB complet (descripteurs, console brute TX/RX, correspondance d'axes,
  // réglages transport et export du rapport de diagnostic JSON).
  import { untrack } from 'svelte';
  import { Bug, FileDown, Play, Radio, RefreshCw, Send, Square, Terminal, TestTube2, Trash2 } from '@lucide/svelte';
  import Section from './Section.svelte';
  import Alerts, { type Alert } from './Alerts.svelte';
  import NumField from './NumField.svelte';
  import { usb, fmtHex16, fmtHex8, parseRawCommand } from '../lib/usb.svelte';
  import { cutting } from '../lib/cutting.svelte';
  import { engine } from '../lib/engine.svelte';
  import { ui } from '../lib/ui.svelte';
  import { num, pct } from '../lib/format';
  import { t, type Key } from '../lib/i18n.svelte';
  import type { AxisMapping } from '../lib/types';

  let rawInput = $state('FG\\x03');
  let rawReadReply = $state(true);

  $effect(() => {
    untrack(() => {
      void usb.refresh();
    });
  });

  const dev = $derived(usb.selectedDevice);
  const defaultMapping = $derived<AxisMapping>(
    engine.machine?.capabilities.dialect === 'gpgl-silhouette'
      ? { swap_axes: true, invert_x: false, invert_y: true }
      : { swap_axes: false, invert_x: false, invert_y: false },
  );
  const effectiveMapping = $derived<AxisMapping>(cutting.axisMapping ?? defaultMapping);

  function setAxisFlag(key: keyof AxisMapping, value: boolean) {
    cutting.setAxisMapping({ ...effectiveMapping, [key]: value });
  }

  function usbErrText(code: string, detail: string): string {
    const short = code.replace(/^usb\./, '');
    const known = ['not_found', 'permission_denied', 'interface_busy', 'disconnected', 'write_failed', 'read_failed', 'cancelled', 'invalid_argument', 'no_bulk_endpoint', 'desktop_required'];
    const base = known.includes(short) ? t(`usb.errors.${short}` as Key) : code;
    return detail ? `${base} (${detail})` : base;
  }

  const alerts = $derived<Alert[]>([
    ...(!usb.isDesktop && !usb.simulate
      ? [{ code: 'usb.desktop_required', severity: 'info' as const, message: t('usb.errors.desktop_required') }]
      : []),
    ...(usb.error ? [{ code: usb.error.code, severity: 'error' as const, message: usbErrText(usb.error.code, usb.error.detail) }] : []),
  ]);

  async function onTestCut() {
    const built = await cutting.buildTestCut();
    if ('error' in built) {
      ui.toast(t(`cut.errors.${built.error.replace(/^(cut|toolpath|gpgl|place)\./, '')}` as Key));
      return;
    }
    const res = await usb.sendBytes(built.gpgl.bytes);
    if (res && !res.cancelled) ui.toast(t('usb.testSent'));
    else if (res?.cancelled) ui.toast(t('usb.cancelledToast'));
  }

  async function onStartCut() {
    const job = cutting.result;
    if (!job) return;
    const res = await usb.sendBytes(job.gpgl.bytes);
    if (res && !res.cancelled) ui.toast(t('usb.jobSent'));
    else if (res?.cancelled) ui.toast(t('usb.cancelledToast'));
  }

  async function onQuickProbe(cmd: string) {
    rawInput = cmd;
    await usb.sendRaw(parseRawCommand(cmd), true);
  }

  async function onSendRaw() {
    const bytes = parseRawCommand(rawInput);
    if (!bytes.length) return;
    await usb.sendRaw(bytes, rawReadReply);
  }

  async function onExportDebug() {
    await usb.exportDebugReport();
    ui.toast(t('usb.debugExported'));
  }
</script>

<Section id="usb" title={t('usb.title')}>
  {#snippet actions()}
    <span class="badge" class:ready={usb.status === 'ready'} class:sending={usb.status === 'sending'} class:err={usb.status === 'error'}>
      {t(`usb.states.${usb.status}` as Key)}
    </span>
  {/snippet}

  <div class="toggles">
    <label class="check">
      <input type="checkbox" checked={usb.simulate} onchange={(e) => usb.setSimulate((e.currentTarget as HTMLInputElement).checked)} />
      <span>{t('usb.simulate')}</span>
    </label>
    <label class="check">
      <input type="checkbox" checked={usb.debugMode} onchange={(e) => usb.setDebugMode((e.currentTarget as HTMLInputElement).checked)} />
      <Bug size={12} />
      <span>{t('usb.debugMode')}</span>
    </label>
  </div>

  {#if !usb.isDesktop}
    <p class="hint">{t('usb.webHint')}</p>
  {/if}

  <div class="device-row">
    <select
      class="input select"
      aria-label={t('usb.device')}
      disabled={usb.busy || usb.devices.length === 0}
      value={usb.selectedId ?? ''}
      onchange={(e) => (usb.selectedId = (e.currentTarget as HTMLSelectElement).value || null)}
    >
      {#if usb.devices.length === 0}
        <option value="">{t('usb.noDevice')}</option>
      {:else}
        {#each usb.devices as d (d.id)}
          <option value={d.id}>
            {d.product ?? fmtHex16(d.pid)} ({fmtHex16(d.vid)}:{fmtHex16(d.pid)}){d.simulated ? ' [SIM]' : ''}
          </option>
        {/each}
      {/if}
    </select>
    <button class="btn icon" type="button" aria-label={t('usb.refresh')} disabled={usb.busy} onclick={() => usb.refresh()}>
      <RefreshCw size={14} />
    </button>
  </div>

  {#if alerts.length}
    <Alerts {alerts} />
  {/if}

  {#if usb.progress && (usb.status === 'sending' || usb.progress.sent_bytes > 0)}
    <div class="progress-box">
      <div class="progress-meta tabular">
        <span>{t('usb.progress', { sent: num(usb.progress.sent_bytes), total: num(usb.progress.total_bytes) })}</span>
        <span>{pct(usb.progress.percent)}</span>
      </div>
      <div class="bar"><div class="fill" style:width="{Math.min(100, usb.progress.percent)}%"></div></div>
    </div>
  {/if}

  <div class="actions">
    <div class="btn-row">
      <button class="btn" type="button" disabled={!dev || usb.busy} onclick={() => usb.probe()}>
        <Radio size={14} /> {t('usb.probe')}
      </button>
      <button class="btn" type="button" disabled={!dev || usb.busy} onclick={onTestCut}>
        <TestTube2 size={14} /> {t('usb.testCut')}
      </button>
    </div>

    {#if usb.status === 'sending'}
      <button class="btn danger" type="button" onclick={() => usb.cancel()}>
        <Square size={14} /> {t('usb.stop')}
      </button>
    {:else}
      <button class="btn primary" type="button" disabled={!dev || !cutting.result || usb.busy} onclick={onStartCut}>
        <Play size={14} /> {t('usb.startCut')}
      </button>
    {/if}
  </div>

  {#if usb.lastProbe}
    <dl class="props">
      <dt>{t('usb.probeStatus')}</dt>
      <dd class="mono">{usb.lastProbe.status_raw ?? '—'}</dd>
      <dt>{t('usb.probeFirmware')}</dt>
      <dd class="mono">{usb.lastProbe.firmware ?? '—'}</dd>
      {#if usb.lastProbe.calibration}
        <dt>{t('usb.probeCalib')}</dt>
        <dd class="mono">{usb.lastProbe.calibration}</dd>
      {/if}
    </dl>
  {/if}

  {#if usb.debugMode}
    <div class="debug-box">
      <div class="debug-head">
        <span class="debug-title"><Terminal size={13} /> {t('usb.debugTitle')}</span>
        <button class="btn quiet sm" type="button" onclick={onExportDebug}>
          <FileDown size={13} /> {t('usb.exportDebug')}
        </button>
      </div>

      <label class="check">
        <input type="checkbox" checked={usb.includeAll} onchange={(e) => usb.setIncludeAll((e.currentTarget as HTMLInputElement).checked)} />
        <span>{t('usb.includeAll')}</span>
      </label>

      {#if dev}
        <div class="subblock">
          <span class="sublabel">{t('usb.descriptors')}</span>
          <pre class="code">{`ID: ${dev.id}
VID:PID: ${fmtHex16(dev.vid)}:${fmtHex16(dev.pid)}  Bus: ${dev.bus_id} #${dev.device_address}
Fab: ${dev.manufacturer ?? '—'} | Prod: ${dev.product ?? '—'}
Serial: ${dev.serial ?? '—'} | Match: ${dev.matched_machine_id ?? '—'}
`}{dev.interfaces
              .map(
                (i) =>
                  `IF #${i.number} (alt ${i.alternate}) cls=${fmtHex8(i.class)}/${fmtHex8(i.subclass)}/${fmtHex8(i.protocol)}\n` +
                  i.endpoints.map((e) => `  EP ${fmtHex8(e.address)} ${e.direction} ${e.transfer_type} max=${e.max_packet_size}`).join('\n'),
              )
              .join('\n') || t('usb.noInterfaces')}</pre>
        </div>
      {/if}

      <div class="subblock">
        <div class="row-between">
          <span class="sublabel">{t('usb.axisDebug')}</span>
          {#if cutting.axisMapping}
            <button class="link" type="button" onclick={() => cutting.setAxisMapping(null)}>{t('usb.axisReset')}</button>
          {/if}
        </div>
        <div class="toggles">
          <label class="check"><input type="checkbox" checked={effectiveMapping.swap_axes} onchange={(e) => setAxisFlag('swap_axes', (e.currentTarget as HTMLInputElement).checked)} /><span>{t('usb.swapAxes')}</span></label>
          <label class="check"><input type="checkbox" checked={effectiveMapping.invert_x} onchange={(e) => setAxisFlag('invert_x', (e.currentTarget as HTMLInputElement).checked)} /><span>{t('usb.invertX')}</span></label>
          <label class="check"><input type="checkbox" checked={effectiveMapping.invert_y} onchange={(e) => setAxisFlag('invert_y', (e.currentTarget as HTMLInputElement).checked)} /><span>{t('usb.invertY')}</span></label>
        </div>
      </div>

      <div class="subblock">
        <span class="sublabel">{t('usb.transportTuning')}</span>
        <NumField
          label={t('usb.chunkSize')}
          value={usb.options.chunk_size}
          kind="count"
          step={64}
          min={64}
          max={65536}
          unit="o"
          onchange={(v) => usb.updateOptions({ chunk_size: Math.max(64, Math.round(v)) })}
        />
        <NumField
          label={t('usb.chunkDelay')}
          value={usb.options.chunk_delay_ms}
          kind="count"
          step={5}
          min={0}
          max={2000}
          unit="ms"
          onchange={(v) => usb.updateOptions({ chunk_delay_ms: Math.max(0, Math.round(v)) })}
        />
      </div>

      <div class="subblock">
        <span class="sublabel">{t('usb.rawConsole')}</span>
        <div class="quick-probes">
          <button class="chip" type="button" disabled={!dev || usb.busy} onclick={() => onQuickProbe('\\x1b\\x05')}>{t('usb.probes.status')}</button>
          <button class="chip" type="button" disabled={!dev || usb.busy} onclick={() => onQuickProbe('FG\\x03')}>{t('usb.probes.firmware')}</button>
          <button class="chip" type="button" disabled={!dev || usb.busy} onclick={() => onQuickProbe('TB71\\x03')}>{t('usb.probes.calib')}</button>
          <button class="chip" type="button" disabled={!dev || usb.busy} onclick={() => onQuickProbe('\\x1b\\x04')}>{t('usb.probes.init')}</button>
        </div>
        <div class="raw-row">
          <input class="input mono" type="text" aria-label={t('usb.rawInput')} bind:value={rawInput} />
          <button class="btn icon" type="button" aria-label={t('usb.rawSend')} disabled={!dev || usb.busy} onclick={onSendRaw}>
            <Send size={13} />
          </button>
        </div>
        <label class="check">
          <input type="checkbox" bind:checked={rawReadReply} />
          <span>{t('usb.rawReadReply')}</span>
        </label>
        {#if usb.lastRaw}
          <pre class="code">{`TX ${usb.lastRaw.sent_bytes} B -> RX ${usb.lastRaw.response_bytes.length} B\nASCII: ${usb.lastRaw.response_ascii || t('usb.emptyReply')}\nHEX:   ${usb.lastRaw.response_hex || '—'}`}</pre>
        {/if}
      </div>

      <div class="subblock">
        <div class="row-between">
          <span class="sublabel">{t('usb.traceLog', { n: usb.traces.length })}</span>
          <button class="btn quiet icon" type="button" aria-label={t('usb.clearLog')} onclick={() => usb.clearTraces()}>
            <Trash2 size={12} />
          </button>
        </div>
        <pre class="code log">{usb.traces.length
            ? usb.traces
                .slice(-60)
                .map((tr) => `[${tr.elapsed_ms}ms] ${tr.direction} (${tr.byte_count}B) ${tr.note}\n  ${tr.ascii || '—'}${tr.hex ? `\n  ${tr.hex}` : ''}`)
                .join('\n')
            : t('usb.noTraces')}</pre>
      </div>
    </div>
  {/if}
</Section>

<style>
  .badge {
    padding: 1px 6px;
    border-radius: 3px;
    background: var(--neutral-tint);
    color: var(--text-secondary);
    font-size: var(--fs-xs);
    font-weight: 500;
  }

  .badge.ready {
    background: var(--success-tint);
    color: var(--success);
  }

  .badge.sending {
    background: var(--accent-tint);
    color: var(--accent-text);
  }

  .badge.err {
    background: var(--danger-tint);
    color: var(--danger-text);
  }

  .toggles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s2) var(--s3);
  }

  .check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    cursor: pointer;
  }

  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .device-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--s1);
  }

  .select {
    width: 100%;
    cursor: pointer;
  }

  .progress-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .progress-meta {
    display: flex;
    justify-content: space-between;
    font-size: var(--fs-xs);
    color: var(--text-secondary);
  }

  .bar {
    height: 6px;
    border-radius: 3px;
    background: var(--track);
    overflow: hidden;
  }

  .fill {
    height: 100%;
    background: var(--accent);
    transition: width 80ms linear;
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }

  .btn-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s1);
  }

  .actions .btn {
    width: 100%;
  }

  .btn.danger {
    background: var(--danger-tint);
    border-color: var(--danger);
    color: var(--danger-text);
  }

  .btn.sm {
    height: 22px;
    padding: 0 6px;
    font-size: var(--fs-xs);
  }

  .props {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px var(--s2);
    margin: 0;
  }

  .props dt {
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .props dd {
    margin: 0;
    text-align: right;
    font-size: var(--fs-xs);
  }

  .mono {
    font-family: var(--mono);
  }

  .debug-box {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    padding-top: var(--s2);
    border-top: 1px solid var(--divider);
  }

  .debug-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s1);
  }

  .debug-title {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: var(--fs-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .subblock {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .row-between {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .sublabel {
    color: var(--text-section);
    font-size: var(--fs-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .link {
    border: 0;
    padding: 0;
    background: none;
    color: var(--accent-text);
    font-size: var(--fs-xs);
  }

  .quick-probes {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .chip {
    padding: 2px 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-control);
    color: var(--text-secondary);
    font: 400 var(--fs-xs) var(--mono);
  }

  .chip:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .raw-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--s1);
  }

  .code {
    margin: 0;
    padding: var(--s2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-control);
    color: var(--text-secondary);
    font: 400 var(--fs-xs) / 1.4 var(--mono);
    overflow-x: auto;
    max-height: 120px;
    white-space: pre-wrap;
    word-break: break-all;
  }

  .code.log {
    max-height: 180px;
  }
</style>
