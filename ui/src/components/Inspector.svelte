<script lang="ts">
  // Panneau droit : paramètres et formulaires. Avec un dessin sélectionné,
  // ses informations (celles du dialogue d'import, en lecture seule) et le
  // bouton Retirer ; sinon, la surface de travail et ce qu'il faut faire.
  import { Trash2 } from '@lucide/svelte';
  import Section from './Section.svelte';
  import DrawingInfo from './DrawingInfo.svelte';
  import Transform from './Transform.svelte';
  import CleanPanel from './CleanPanel.svelte';
  import CutPanel from './CutPanel.svelte';
  import UsbPanel from './UsbPanel.svelte';
  import Segmented from './Segmented.svelte';
  import NumField from './NumField.svelte';
  import Alerts, { type Alert } from './Alerts.svelte';
  import { tools } from '../lib/tools.svelte';
  import { engine, type Machine } from '../lib/engine.svelte';
  import type { Drawing } from '../lib/document.svelte';
  import { ui } from '../lib/ui.svelte';
  import { fmtLen } from '../lib/format';
  import { tip } from '../lib/tip';
  import { t, type Key } from '../lib/i18n.svelte';

  let {
    machine,
    drawing,
    count,
    onremove,
  }: { machine: Machine | null; drawing: Drawing | null; count: number; onremove: (id: number) => void } = $props();

  const spec = $derived(engine.machines.find((m) => m.id === machine?.id) ?? null);
  const mediaSpec = $derived(spec?.media.find((x) => x.id === machine?.media) ?? null);

  let widthDraft = $state(0);
  let heightDraft = $state(0);
  let sizeInvalid = $state<'width' | 'height' | null>(null);

  $effect(() => {
    if (machine) {
      widthDraft = machine.width;
      heightDraft = machine.height;
      sizeInvalid = null;
    }
  });

  async function selectMachine(id: string) {
    const next = engine.machines.find((m) => m.id === id);
    if (!next) return;
    const def = next.media.find((x) => x.id === next.default_media) ?? next.media[0];
    if (!def) return;
    sizeInvalid = null;
    await engine.setMachine({
      machine_id: next.id,
      media_id: def.id,
      width: def.default_width,
      height: def.default_height,
    });
  }

  async function selectMedia(mediaId: string) {
    if (!spec) return;
    const next = spec.media.find((x) => x.id === mediaId);
    if (!next) return;
    sizeInvalid = null;
    await engine.setMachine({
      machine_id: spec.id,
      media_id: next.id,
      width: next.default_width,
      height: next.default_height,
    });
  }

  async function commitSize(axis: 'width' | 'height', value: number) {
    if (!machine) return;
    const width = axis === 'width' ? value : machine.width;
    const height = axis === 'height' ? value : machine.height;
    if (axis === 'width') widthDraft = value;
    else heightDraft = value;
    const res = await engine.setMachine({
      machine_id: machine.id,
      media_id: machine.media,
      width,
      height,
    });
    sizeInvalid = 'error' in res ? axis : null;
  }

  const machineAlerts = $derived<Alert[]>(
    engine.machineError
      ? [
          {
            code: engine.machineError,
            severity: 'error',
            message: t(`bed.errors.${engine.machineError.replace('machine.', '')}` as Key, {
              wMin: fmtLen(mediaSpec?.width_min, ui.units, 0),
              wMax: fmtLen(mediaSpec?.width_max, ui.units, 0),
              hMin: fmtLen(mediaSpec?.height_min, ui.units, 0),
              hMax: fmtLen(mediaSpec?.height_max, ui.units, 0),
            }),
          },
        ]
      : [],
  );
</script>

{#if tools.active === 'clean'}
  <CleanPanel {drawing} />
{:else if tools.active === 'cut'}
  <CutPanel />
  <UsbPanel />
{/if}
{#if drawing && tools.active !== 'cut'}
  {#if tools.active !== 'clean'}<Transform {drawing} />{/if}
  <Section id="drawing" title={t('drawing.title')}>
    {#snippet actions()}
      <button class="btn quiet icon" type="button" use:tip={t('drawing.removeHint')} aria-label={t('drawing.remove')} onclick={() => onremove(drawing.id)}><Trash2 size={14} /></button>
    {/snippet}
    <p class="name">{drawing.name} <span class="format">{drawing.report.format.toUpperCase()}</span></p>
    <DrawingInfo report={drawing.report} placement={drawing.placement} />
    <button class="btn" type="button" onclick={() => onremove(drawing.id)}><Trash2 size={14} /> {t('drawing.remove')}</button>
  </Section>
{:else if tools.active !== 'clean' && tools.active !== 'cut'}
  <p class="empty">{t(count ? 'bed.select' : 'bed.empty')}</p>
{/if}
{#if machine}
  <Section id="bed" title={t('bed.title')}>
    {#if engine.machines.length > 0}
      <label class="row">
        <span class="label">{t('bed.machine')}</span>
        <select
          class="input select"
          aria-label={t('bed.machine')}
          value={machine.id}
          onchange={(e) => selectMachine((e.currentTarget as HTMLSelectElement).value)}
        >
          {#each engine.machines as m (m.id)}
            <option value={m.id}>{m.name}</option>
          {/each}
        </select>
      </label>
    {/if}

    {#if spec && spec.media.length > 1}
      <div class="media">
        <span class="label">{t('bed.media')}</span>
        <Segmented
          label={t('bed.media')}
          value={machine.media}
          onchange={selectMedia}
          options={spec.media.map((m) => ({ id: m.id, label: t(`bed.medias.${m.id}` as Key) }))}
        />
      </div>
    {/if}

    {#if mediaSpec?.width_adjustable}
      <NumField
        label={t('bed.width')}
        value={widthDraft}
        kind="length"
        decimals={1}
        step={10}
        invalid={sizeInvalid === 'width'}
        hint={t('bed.rangeHint', { min: fmtLen(mediaSpec.width_min, ui.units, 0), max: fmtLen(mediaSpec.width_max, ui.units, 0) })}
        onchange={(v) => commitSize('width', v)}
      />
    {/if}

    {#if mediaSpec?.height_adjustable}
      <NumField
        label={t('bed.height')}
        value={heightDraft}
        kind="length"
        decimals={1}
        step={10}
        invalid={sizeInvalid === 'height'}
        hint={t('bed.rangeHint', { min: fmtLen(mediaSpec.height_min, ui.units, 0), max: fmtLen(mediaSpec.height_max, ui.units, 0) })}
        onchange={(v) => commitSize('height', v)}
      />
    {/if}

    {#if machineAlerts.length}
      <Alerts alerts={machineAlerts} />
    {/if}

    <dl class="props">
      {#if !mediaSpec?.width_adjustable}
        <dt>{t('bed.width')}</dt>
        <dd class="tabular">{fmtLen(machine.width, ui.units, 1)}</dd>
      {/if}
      {#if !mediaSpec?.height_adjustable}
        <dt>{t('bed.height')}</dt>
        <dd class="tabular">{fmtLen(machine.height, ui.units, 1)}</dd>
      {/if}
      <dt>{t('bed.origin')}</dt>
      <dd>{t('bed.originValue')}</dd>
      <dt>{t('bed.feed')}</dt>
      <dd>{t(`bed.feeds.${machine.feed_edge}` as Key)}</dd>
      <dt>{t('bed.protocol')}</dt>
      <dd class="tabular">{t(`bed.dialects.${machine.capabilities.dialect}` as Key)}</dd>
    </dl>
  </Section>
{/if}

<style>
  .empty {
    margin: 0;
    padding: var(--s3);
    border-bottom: 1px solid var(--divider);
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .name {
    margin: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .format {
    padding: 1px 5px;
    border-radius: 3px;
    background: var(--neutral-tint);
    color: var(--text-secondary);
    font-size: var(--fs-xs);
  }

  .btn {
    align-self: flex-start;
  }

  .row {
    display: grid;
    grid-template-columns: 76px minmax(0, 1fr);
    align-items: center;
    gap: var(--s2);
  }

  .media {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .label {
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .select {
    width: 100%;
    cursor: pointer;
  }

  .props {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px var(--s2);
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
</style>
