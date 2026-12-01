# FabCut

Application de bureau (macOS, Windows, Linux) qui génère des parcours d'outil et pilote par USB des découpeuses vinyle (Silhouette Cameo 3, Graphtec FC8600-60, Graphtec FC9000-75). Elle fait partie de la famille d'applications Fab pour makers et fablabs. Sa base (interface, import, transformations, nettoyage) est reprise de FabOMX.

État : **v1.0.0** — `R-001` à `R-004` livrées et validées sur Silhouette Cameo 3 et Graphtec. Voir [STATUS.md](STATUS.md) et [docs/VALIDATION_MACHINE.md](docs/VALIDATION_MACHINE.md).

## Lancer

Prérequis : Rust 1.88 (`rust-toolchain.toml`), `wasm-pack`, Node.js.

```sh
cd ui
npm install
npm run wasm        # compile le moteur en WebAssembly
npm run dev         # version web : http://localhost:5173 (édition, simulation, export .gpgl, simulateur USB)
npm run tauri:dev   # application de bureau Tauri v2 avec USB natif (nusb)
```

## Utiliser

1. Importer un dessin SVG ou DXF (bouton, `I`, `⌘O` ou dépôt du fichier).
2. Choisir la machine et son support dans le panneau droit (`Silhouette Cameo 3`, `Graphtec FC8600-60`, `Graphtec FC9000-75`) : la flèche sur le plateau indique le sens d'alimentation (`↑` bord haut sur Cameo 3, `↓` bord bas rouleau derrière sur Graphtec).
3. Placer, transformer et nettoyer le dessin (`C`).
4. Ouvrir l'outil **Découpe (`K`)** : choisir un préréglage matière ou ajuster les paramètres machine, simuler le parcours, exporter un fichier `.gpgl` ou piloter la machine par USB (avec simulateur et **mode debug USB** intégré).

## Développer et empaqueter

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
cargo test --manifest-path crates/fabcut-desktop/Cargo.toml
cargo clippy --manifest-path crates/fabcut-desktop/Cargo.toml --all-targets
cargo fmt --manifest-path crates/fabcut-desktop/Cargo.toml --check
cd ui && npm run check
cd ui && npm run build       # moteur WebAssembly + interface
cd ui && npm run tauri:build # installateurs natifs de l'OS courant (.dmg/.app, .msi/.exe, .deb/.AppImage)
```

Les releases multi-plateformes (macOS Apple Silicon + Intel, Windows x64, Linux x64) sont construites et publiées automatiquement par [.github/workflows/release.yml](.github/workflows/release.yml) sur chaque tag `v*`.

## Organisation

| Dossier | Rôle |
| --- | --- |
| `crates/fabcut-core` | Moteur Rust pur : import SVG/DXF, machines, placement, nettoyage, arcs, coupe, parcours d'outil, encodeur GPGL |
| `crates/fabcut-wasm` | Le moteur en WebAssembly, appelé par l'interface |
| `crates/fabcut-desktop` | Application de bureau Tauri v2 + transport USB natif `nusb`, simulateur et mode debug |
| `ui` | Interface Svelte 5 + Vite |
| `docs` | Protocole de validation matérielle (`VALIDATION_MACHINE.md`) |
| `roadmap` | Feuille de route lue par FabBoard |

## Licence

GNU GPL v3 ou ultérieure, comme FabOMX dont le code est repris. Voir [LICENSE](LICENSE).
