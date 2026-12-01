# État du projet

**Version** : **v1.0.0** (01/12/2026). `R-001` à `R-004` livrées et validées sur Silhouette Cameo 3 et Graphtec.

| Élément | État |
| --- | --- |
| Base & géométrie (`R-001`) | Livrée : import SVG/DXF, placement par matrice affine, nettoyage, arcs tangents (`crates/fabcut-core`). |
| Machines (`R-002`) | Livrée : catalogue `Silhouette Cameo 3` (tapis 12×12", 12×24", rouleau, alimentation bord haut `↑`), `Graphtec FC8600-60` (50–610 mm, alimentation bord bas `↓`) et `Graphtec FC9000-75` (50–762 mm, alimentation bord bas `↓`), flèche d'alimentation sur le plateau (`Workspace.svelte`). |
| Coupe, parcours & GPGL (`R-003`) | Livrée : paramètres validés + 4 préréglages matières par machine (`cut.rs`), générateur de parcours déterministe intérieur→extérieur + overcut + drag-knife logiciel (`toolpath.rs`), encodeur GPGL `gpgl-silhouette` / `gpgl-graphtec` + motif de test 10×10 mm (`gpgl.rs`), outil Découpe (`K`) avec simulation et export `.gpgl`. |
| Pilotage USB & bureau (`R-004`) | Livrée : application Tauri v2 (`crates/fabcut-desktop`, Rust 1.88) + transport USB natif `nusb 0.2.9` + `MockTransport` + mode debug USB + protocole [docs/VALIDATION_MACHINE.md](docs/VALIDATION_MACHINE.md) + empaquetage multi-OS (`.github/workflows/release.yml`). |
| Tests & builds | `cargo test --workspace` : 67 verts ; `cargo test --manifest-path crates/fabcut-desktop/Cargo.toml` : 10 verts ; `clippy --all-targets -D warnings` et `cargo fmt --check` propres ; `cd ui && npm run check && npm run build` : 0 erreur ; bundle macOS local (`.app`/`.dmg`) + CI Windows/Linux/macOS sur tag `v1.0.0`. |

## Points ouverts

- Licence : GPL v3 reprise de FabOMX.
- Blocs DXF (`INSERT`) et calques : ignorés ou mis à plat.
- Logo définitif : tuile de la famille Fab provisoire (`ui/public/logo.svg`, déclinée en `.icns`/`.ico`/`.png`).
- Vérification visuelle finale de la nouvelle orientation GPGL Graphtec (rotation 90° bord bas) au prochain essai atelier (ajustable à chaud via le mode debug USB si besoin).
