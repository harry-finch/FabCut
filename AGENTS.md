# Consignes pour les agents

> Ce fichier est repris dans CLAUDE.md.

FabCut génère des parcours d'outil et pilote par USB des découpeuses vinyle (Silhouette Cameo 3, Graphtec FC8600-60, Graphtec FC9000-75). Workspace Rust (`fabcut-core` pur, `fabcut-wasm`) + application de bureau Tauri v2 (`crates/fabcut-desktop`, exclue du workspace moteur) + interface Svelte 5 dans `ui/`, base reprise de FabOMX. Lire [README.md](README.md) et [STATUS.md](STATUS.md) avant de modifier.

## Skills à utiliser (`.agents/skills/`)

Copiées dans `.agents/skills/` (liens dans `.claude/skills/`) depuis la bibliothèque de skills.

- `cam-geometry` : Implement or review 2D/2.5D CAM geometry, cutter compensation, pockets, contours, tabs, leads, ramps, or related toolpath algorithms.
- `cam-ux-ui` : Design, implement, or review UX/UI for CAM workflows, geometry selection, operation setup, simulation, warnings, or machine/job configuration.
- `cam-validation` : Design or run CAM correctness tests, regression fixtures, golden tests, invariants, simulation checks, or physical validation protocols.
- `chef-orchestre` : Orchestrer des projets de développement logiciel dans Codex en qualifiant la demande, décomposant les tâches, déléguant sélectivement à des sous-agents selon la complexité et le coût, contrôlant…
- `fab-cleanup` : Nettoyer un projet — retirer ce qui ne sert plus (dossiers reconstructibles, résidus non suivis, fichiers suivis devenus inutiles) sans rien perdre d'irrécupérable. Utiliser quand l'utilisateur lance…
- `fab-design-system` : Thème, style graphique et philosophie UX communs aux applications Fab (FabSpeed, FabVents et les suivantes) pour makers et fablabs. Utiliser pour créer une nouvelle application de la famille, ajouter…
- `fab-roadmap` : Feuille de route d'un projet au format de FabBoard (dossier roadmap/) — spécifier une idée avec l'utilisateur et la transformer en spécification détaillée, tenir les statuts à jour pendant le…
- `project-documentation` : Contrat de documentation commun aux projets Fab (FabSpeed, FabVents, FabWeave, FabBoard et les suivants) — README, AGENTS.md repris par CLAUDE.md, STATUS.md, feuille de route (renvoi à fab-roadmap)…

## Feuille de route

La feuille de route est dans `roadmap/`, versionnée avec le projet. `ROADMAP.md` en est la vue générée : ne pas le modifier à la main.

- `roadmap/items/` : un fichier par élément (`R-001-titre.md`). Statuts : `idee`, `specifiee`, `en-cours`, `a-tester`, `livree`, `abandonnee`. À partir de `specifiee`, le corps suit la spécification (But, Inclus, Hors périmètre, Dépendances, Critères d'acceptation, Vérifications de l'utilisateur).
- `roadmap/ordre.txt` : l'ordre de priorité des éléments restants.
- `roadmap/actions/` : ce que l'utilisateur doit faire (valider, tester, fournir, décider).

Quand tu t'arrêtes pour attendre l'utilisateur, crée une action, puis à la reprise lis les réponses des actions faites :

```
fabboard action add --type valider "Valider la spécification" --element R-001
fabboard roadmap lint
```

`fabboard` est la ligne de commande de FabBoard (`fabboard roadmap`, `fabboard action`, `fabboard doctor`). Le format complet est décrit dans le dépôt de FabBoard (`docs/FORMAT.md`).

## Règles

- `fabcut-core` reste pur : aucune IO, aucun réseau, aucune dépendance d'interface ; déterministe.
- Millimètres et degrés dans le moteur et dans les fichiers ; les pouces ne sont qu'un affichage.
- Repère du moteur : origine en bas à gauche de la surface, Y vers le haut. L'espace de travail retourne l'axe.
- Les valeurs ne sont jamais corrigées en silence : une valeur hors domaine produit une erreur ou un avertissement à code stable.
- Disposition propre à la famille FabOMX/FabCut, écart voulu à `fab-design-system` : palette d'outils étroite (44 px) à gauche, paramètres et formulaires à droite.
- Importer est une action, pas un outil : il ouvre le choix du fichier sans changer l'outil actif ; un dessin posé ramène à l'outil Sélection. Le dialogue d'import signale ce qu'il faudra nettoyer ; il ne répare que si « Nettoyer à l'import » est coché.
- Import : lignes, arcs et cercles restent exacts ; les autres courbes deviennent des arcs tangents à 0,01 mm près (`CURVE_TOL`, `arcs::biarcs`).
- Un dessin posé garde sa géométrie d'origine (dans le moteur) et une seule matrice affine : toute transformation se compose à cette matrice et se recalcule depuis l'origine (`place.rs`). `ui/src/lib/affine.ts` reprend les formules d'`Affine` du moteur : les garder identiques.
- Nettoyage (`clean.rs`) : rien n'est inventé ; un nettoyage range une nouvelle géométrie sous un nouvel identifiant dans le moteur, l'ancienne reste pour annuler.
- Catalogue des machines (`machine.rs`) : Silhouette Cameo 3 (tapis 12×12", 12×24", rouleau), Graphtec FC8600-60 (laize 50–610 mm) et Graphtec FC9000-75 (laize 50–762 mm).
- Parcours d'outil (`toolpath.rs`) et GPGL (`gpgl.rs`) : aplatissement des arcs à `TOOLPATH_TOL = 0,05 mm` (distinct de `CURVE_TOL = 0,01 mm`), tri contours intérieurs avant extérieurs, dialectes GPGL isolés (`gpgl-silhouette` / `gpgl-graphtec`) et strictement déterministes.
- Pilotage USB (`crates/fabcut-desktop`) : Tauri `~2.11.6` + `tauri-build ~2.6.3` (`resolver = "3"`, compatible Rust 1.88) + `nusb 0.2.9` derrière le trait `UsbTransport` (`NusbTransport` + `MockTransport`), mode debug USB intégré.
- Interface : aucune couleur en dur dans les composants ni dans le dessin de l'espace de travail, tout passe par les jetons de `ui/src/app.css` ; textes par `t('clé')`, `fr.ts` est la référence et `en.ts` a les mêmes clés.
- Mettre à jour la documentation dans le même changement que le comportement.

## Commandes

- Installation : `cd ui && npm install` (Rust 1.88, `wasm-pack`, Node.js).
- Tests moteur : `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --all --check`.
- Tests bureau/USB : `cargo test --manifest-path crates/fabcut-desktop/Cargo.toml`, `cargo clippy --manifest-path crates/fabcut-desktop/Cargo.toml --all-targets`, `cargo fmt --manifest-path crates/fabcut-desktop/Cargo.toml --check`.
- Vérification UI : `cd ui && npm run check`.
- Moteur pour l'interface : `cd ui && npm run wasm` (relancer après une modification du moteur).
- Développement web : `cd ui && npm run dev` → http://localhost:5173
- Développement bureau (USB natif) : `cd ui && npm run tauri:dev`
- Build : `cd ui && npm run build` (web + WASM), `cd ui && npm run tauri:build` (bureau).
