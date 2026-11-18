# FabCut

Application qui génère des parcours d'outil pour découpeuses vinyle (Silhouette Cameo 3, Graphtec Cutting Pro). Elle fait partie de la famille d'applications Fab pour makers et fablabs. Sa base (interface, import, transformations, nettoyage) est reprise de FabOMX.

État : base reprise de FabOMX (R-001), en attente d'essai. Voir [STATUS.md](STATUS.md).

## Lancer

Prérequis : Rust 1.88 (`rust-toolchain.toml`), `wasm-pack`, Node.js.

```sh
cd ui
npm install
npm run wasm     # compile le moteur en WebAssembly
npm run dev      # http://localhost:5173
```

## Utiliser

Importer un dessin SVG ou DXF (bouton, I, ⌘O ou dépôt du fichier), le placer sur la surface de travail (déplacer, tourner, mettre à l'échelle, miroirs), puis le nettoyer. La surface est provisoire (305 × 305 mm) en attendant les machines.

## Développer

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
cd ui && npm run check
cd ui && npm run build     # moteur compris
```

## Organisation

| Dossier | Rôle |
| --- | --- |
| `crates/fabcut-core` | Moteur Rust pur : import SVG/DXF, placement, nettoyage, arcs |
| `crates/fabcut-wasm` | Le moteur en WebAssembly, appelé par l'interface |
| `ui` | Interface Svelte 5 + Vite |
| `roadmap` | Feuille de route lue par FabBoard |

## Licence

GNU GPL v3 ou ultérieure, comme FabOMX dont le code est repris. Voir [LICENSE](LICENSE).
