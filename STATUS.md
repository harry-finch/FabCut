# État du projet

**Jalon** : aucun défini. `R-001` livrée (18/11/2026) ; `R-002`, `R-003` et `R-004` développées et au statut `a-tester` (28/11/2026), avec actions utilisateur et protocole matériel préparés pour essais ultérieurs sur machines.

| Élément | État |
| --- | --- |
| Base & géométrie (`R-001`) | Livrée : import SVG/DXF, placement par matrice affine, nettoyage, arcs tangents (`crates/fabcut-core`). |
| Machines (`R-002`) | `a-tester` (`A-008`, `A-009`) : catalogue `Silhouette Cameo 3` (tapis 12×12", 12×24", rouleau), `Graphtec FC8600-60` (50–610 mm) et `Graphtec FC9000-75` (50–762 mm) dans `crates/fabcut-core/src/machine.rs`, pont WASM et sélecteur dans `ui/src/components/Inspector.svelte`. |
| Coupe, parcours & GPGL (`R-003`) | `a-tester` (`A-010`–`A-012`) : paramètres validés + 4 préréglages matières par machine (`cut.rs`), générateur de parcours déterministe intérieur→extérieur + overcut + drag-knife logiciel (`toolpath.rs`), encodeur GPGL `gpgl-silhouette` / `gpgl-graphtec` + motif de test 10×10 mm (`gpgl.rs`), outil Découpe (`K`) avec simulation sur canevas et export `.gpgl`. |
| Pilotage USB & bureau (`R-004`) | `a-tester` (`A-013`–`A-015`) : application Tauri v2 (`crates/fabcut-desktop`, Rust 1.88) + transport USB natif `nusb 0.2.9` + `MockTransport` (simulateur 3 découpeuses) + **mode debug USB** (descripteurs complets, console brute TX/RX ASCII+hex, correspondance d'axes GPGL sans recompilation, réglages chunk/délai, export rapport JSON) + protocole [docs/VALIDATION_MACHINE.md](docs/VALIDATION_MACHINE.md). |
| Tests automatisés | `cargo test --workspace` : 67 verts ; `cargo test --manifest-path crates/fabcut-desktop/Cargo.toml` : 10 verts ; `clippy --all-targets -D warnings` et `cargo fmt --check` propres sur les deux crates ; `cd ui && npm run check` : 0 erreur ; `cd ui && npm run build` : réussi (28/11/2026). |

## Non vérifié

- Essais physiques sur machines réelles (**Silhouette Cameo 3**, **Graphtec FC8600-60 / FC9000-75**) : l'utilisateur n'a pas encore accès aux machines. Hypothèses matérielles isolées et ajustables en mode debug : orientation `AxisMapping` par dialecte, PID USB exacts FC8600/FC9000, commandes exactes AutoBlade (`TF`) et vitesse/force Graphtec (`TC1`/`TC3`/`TC5`), et éventuelle prise en charge de l'interface `0x07` par CUPS sur macOS.
- Rendu interactif dans la fenêtre Tauri / navigateur (non lancé manuellement en session).

## Points ouverts

- Licence : GPL v3 reprise de FabOMX, à confirmer.
- Blocs DXF (`INSERT`) et calques : ignorés ou mis à plat.
- Icône d'application définitive : `crates/fabcut-desktop/icons/icon.png` reprend la tuile provisoire `ui/public/logo.svg`.
- Branche courante : `fabboard/mise-d-equerre` (non fusionnée dans `main`).
- Actions en attente de l'utilisateur : `A-008` à `A-015`, voir [ROADMAP.md](ROADMAP.md).
