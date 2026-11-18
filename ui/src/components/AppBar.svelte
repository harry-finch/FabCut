<script lang="ts">
  // Barre d'application : identité (logo, nom, sous-titre), réglages
  // d'affichage (unités, langue, thème) et aide.
  import { CircleHelp, Monitor, Moon, Sun } from '@lucide/svelte';
  import { theme, THEMES } from '../lib/theme.svelte';
  import { ui } from '../lib/ui.svelte';
  import { tip } from '../lib/tip';
  import { i18n, LOCALES, t } from '../lib/i18n.svelte';
  import { APP_NAME } from '../lib/app';
</script>

<header class="bar">
  <div class="brand">
    <img class="logo" src="/logo.svg" alt="" width="24" height="24" />
    <span class="name">{APP_NAME}</span>
    <span class="tag">{t('app.tagline')}</span>
  </div>

  <div class="right">
    <div class="units" role="radiogroup" aria-label={t('app.units')}>
      {#each [['mm', 'mm'], ['in', t('app.inches')]] as [id, label] (id)}
        <button type="button" role="radio" aria-checked={ui.units === id} class:on={ui.units === id} onclick={() => (ui.units = id as 'mm' | 'in')}>{label}</button>
      {/each}
    </div>
    <div class="units" role="radiogroup" aria-label={t('app.language')}>
      {#each LOCALES as l (l.id)}
        <button type="button" role="radio" aria-checked={i18n.locale === l.id} aria-label={l.label} class:on={i18n.locale === l.id} onclick={() => i18n.set(l.id)}>{l.id.toUpperCase()}</button>
      {/each}
    </div>
    <div class="units theme" role="radiogroup" aria-label={t('app.theme')}>
      {#each THEMES as th (th)}
        {@const Icon = { system: Monitor, light: Sun, dark: Moon }[th]}
        <button type="button" role="radio" aria-checked={theme.choice === th} aria-label={t(`app.themes.${th}`)} class:on={theme.choice === th} use:tip={t(`app.themes.${th}`)} onclick={() => theme.set(th)}><Icon size={12} /></button>
      {/each}
    </div>
    <button class="btn quiet icon" type="button" use:tip={`${t('app.help')} (?)`} aria-label={t('app.help')} onclick={() => (ui.help = true)}>
      <CircleHelp size={16} />
    </button>
  </div>
</header>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s4);
    height: 42px;
    padding: 0 var(--s3);
    background: var(--bg-chrome);
    border-bottom: 1px solid var(--border);
  }

  /* Liseré d'identité : 2 px en haut de la fenêtre, seul grand usage de la couleur d'identité. */
  .bar::before {
    content: '';
    position: absolute;
    inset: 0 0 auto 0;
    height: 2px;
    background: var(--identity);
    opacity: 0.85;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .logo {
    width: 24px;
    height: 24px;
    display: block;
  }

  .name {
    font-weight: 700;
    font-size: var(--fs-lg);
    letter-spacing: -0.01em;
  }

  .tag {
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  @media (max-width: 1100px) {
    .tag {
      display: none;
    }
  }

  .right {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  /* Mini-sélecteurs de la barre (24 px) : même dessin que Segmented, plus bas. */
  .units {
    display: flex;
    height: 24px;
    padding: 2px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .units button {
    padding: 0 var(--s2);
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .units button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .theme button {
    display: grid;
    place-items: center;
    padding: 0 6px;
  }
</style>
