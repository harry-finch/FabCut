<!-- Généré par FabBoard depuis roadmap/ : ne pas modifier à la main. -->

# FabCut : feuille de route

**Avancement : 1 livrés sur 4** (25 %)

## Restant à faire

1. **[R-002 Définir les machines](roadmap/items/R-002-definir-les-machines.md)** · À tester
   Déclarer les machines (Silhouette Cameo 3, Graphtec FC8600-60 et FC9000-75) : surfaces de coupe, supports (tapis ou rouleau), plages de paramètres et sélection dans l'interface.
2. **[R-003 Régler les paramètres de coupe](roadmap/items/R-003-regler-les-parametres-de-coupe.md)** · À tester
   Régler les paramètres de coupe (vitesse, force, lame, passes, déport) avec préréglages matières selon la machine, générer et prévisualiser le parcours d'outil, et exporter le fichier GPGL.
3. **[R-004 Piloter la machine par USB](roadmap/items/R-004-piloter-la-machine-par-usb.md)** · Spécifiée
   Emballer FabCut en application de bureau Tauri v2 avec transport USB natif Rust (nusb) pour détecter, interroger et piloter les découpeuses (Silhouette Cameo 3, Graphtec FC8600/FC9000), avec simulateur et protocole d'essai matériel prêt.

## Actions à faire

- [ ] [A-008](roadmap/actions/A-008-verifier-les-machines-et-surfaces-dans-fabcut.md) Vérifier les machines et surfaces dans FabCut (tester, R-002)
- [ ] [A-009](roadmap/actions/A-009-verifier-les-bornes-et-libelles-machines-fr-en.md) Vérifier les bornes et libellés machines FR/EN (tester, R-002)
- [ ] [A-010](roadmap/actions/A-010-verifier-l-ordre-de-coupe-et-la-simulation-dans.md) Vérifier l'ordre de coupe et la simulation dans l'outil Découpe (tester, R-003)
- [ ] [A-011](roadmap/actions/A-011-verifier-les-prereglages-matieres-et-plages-de.md) Vérifier les préréglages matières et plages de coupe par machine (tester, R-003)
- [ ] [A-012](roadmap/actions/A-012-inspecter-un-fichier-gpgl-exporte-depuis-fabcut.md) Inspecter un fichier GPGL exporté depuis FabCut (tester, R-003)

## Livré

### Sans jalon

- [R-001 Reprendre la base de FabOMX](roadmap/items/R-001-reprendre-la-base-de-fabomx.md) · livrée le 2026-11-18
  Reprendre de FabOMX la disposition de l'interface, l'importation de SVG et DXF, et les outils de transformation des dessins.
