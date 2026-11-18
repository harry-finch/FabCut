---
id: R-001
titre: "Reprendre la base de FabOMX"
resume: "Reprendre de FabOMX la disposition de l'interface, l'importation de SVG et DXF, et les outils de transformation des dessins."
statut: livree
cree: 2026-11-18
maj: 2026-11-18
livree: 2026-11-18
---

## But

Partir d'une base qui marche au lieu de repartir de zéro : FabCut reprend de FabOMX sa disposition d'interface, l'import de dessins SVG et DXF, les outils de transformation et le nettoyage. À la fin, l'utilisateur ouvre FabCut, importe un dessin, le place sur la surface de travail, le transforme et le nettoie, comme dans FabOMX. Rien ne se découpe encore.

## Inclus

- Le code est **copié** depuis FabOMX (moteur et interface) puis renommé en FabCut ; il n'y a aucune dépendance entre les deux dépôts. Même pile : moteur Rust pur et sa version WebAssembly dans un workspace Cargo, interface Svelte 5 dans `ui/`, servie sur http://localhost:5173 par `npm run dev`.
- Disposition de FabOMX : palette d'outils étroite à gauche, espace de travail au centre, paramètres et formulaires à droite ; barre d'application et barre d'état de la famille Fab (couleur d'identité de FabCut), FR/EN, sombre/clair, mm/pouces, préférences retrouvées d'une session à l'autre.
- Import SVG et DXF avec son dialogue : aperçu, unité lue ou modifiable, dimensions, éléments, avertissements, refus d'un fichier étranger ; bouton, raccourci et dépôt de fichier ; plusieurs dessins ; sélection, retrait.
- Transformations : déplacer, tourner (±90° et angle libre), mettre à l'échelle (cadenas des proportions), miroirs, point de référence à 9 points, gestes à la souris, flèches du clavier, accrochages, annuler / rétablir.
- Nettoyage : les six opérations de FabOMX avec aperçu, comptes, liste des défauts et « Nettoyer à l'import ».
- Surface de travail **provisoire** unique, de 305 × 305 mm (hypothèse, reprise de FabOMX : un tapis de 12 pouces), avec grille, origine, zoom, recadrage et signalement du débord. R-002 la remplace par la surface de la machine choisie.
- Les moteurs et composants propres au jet d'eau ne sont pas repris ; les textes, noms et libellés « ProtoMAX », « OMX », « jet d'eau » n'apparaissent nulle part dans FabCut.
- `README.md`, `AGENTS.md` (commandes, règles de FabOMX qui s'appliquent : moteur pur, mm et degrés, valeurs jamais corrigées en silence, aucune couleur en dur, textes par clés), `STATUS.md` et `roadmap/projet.toml` mis à jour ; licence reprise de FabOMX (à confirmer, voir Dépendances).

## Hors périmètre

- Tout ce qui touche à la découpe de FabOMX : côtés de coupe, qualité, amorces et perçages, onglets, ordre de coupe et parcours, export OMX.
- Enregistrer et rouvrir un travail, fichiers récents.
- L'application de bureau (Tauri) : le pilotage USB (R-004) décidera entre WebUSB et bureau.
- Les machines et leur surface (R-002), les paramètres de coupe (R-003), le pilotage USB (R-004).
- Logo et figure de la carte (action A-001 pour la figure).
- Les blocs DXF (`INSERT`) et les calques restent ignorés ou mis à plat, comme dans FabOMX.

## Dépendances

Aucun élément requis. Le dépôt FabOMX est lu en local (`../FabOMX`). Licence de FabCut : à confirmer par l'utilisateur (elle suit celle de FabOMX, reprise du code).

## Critères d'acceptation

- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --all --check` et `cd ui && npm run check` passent sans erreur ni avertissement ; les tests repris de FabOMX pour l'import, le placement, le nettoyage et les arcs passent, sur les mêmes fichiers d'exemple SVG et DXF.
- `cd ui && npm run dev` ouvre l'application sur http://localhost:5173 ; la barre d'état affiche le moteur prêt et sa version.
- À 1440 px (sombre) et 1100 px (clair) : palette à gauche, surface au centre, paramètres à droite, aucun défilement horizontal.
- Un SVG et un DXF d'exemple s'importent avec leurs dimensions et leur unité ; un fichier étranger est refusé avec la raison.
- Déplacer, tourner, mettre à l'échelle et miroir donnent les mêmes valeurs que FabOMX sur un même dessin ; annuler et rétablir restituent chaque étape.
- Le nettoyage supprime les doublons et ferme les jonctions sous le seuil, avec les mêmes comptes que FabOMX sur les mêmes fichiers.
- Un dessin qui dépasse 305 × 305 mm est signalé.
- Une recherche de « ProtoMAX », « OMX » et « jet d'eau » dans le dépôt ne trouve rien en dehors de la documentation d'origine (crédit à FabOMX).
- Aucune couleur en dur dans les composants ; `en.ts` a les mêmes clés que `fr.ts`.

## Vérifications de l'utilisateur

- Ouvrir FabCut dans le navigateur et dire si la disposition (palette, surface, paramètres) convient.
- Importer ses propres fichiers SVG et DXF de découpe vinyle et dire si les dimensions et les contours sont justes.
- Transformer un dessin (déplacer, tourner, échelle, miroir) et dire si les gestes et les valeurs sont justes.
- Nettoyer un de ses fichiers et dire si le résultat est celui qu'il attend pour une découpe vinyle.
