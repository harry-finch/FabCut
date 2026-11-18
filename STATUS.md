# État du projet

**Jalon** : aucun défini. R-001 (reprendre la base de FabOMX) développé le 18/11/2026, en attente d'essai.

| Élément | État |
| --- | --- |
| Moteur | `fabcut-core` copié de FabOMX : import SVG et DXF, placement par matrice, nettoyage, arcs ; surface provisoire 305 × 305 mm. Découpe jet d'eau (côtés, amorces, parcours, OMX) non reprise. |
| Interface | Disposition de FabOMX : palette (Sélection, Main, Importer, Déplacer, Tourner, Échelle, Nettoyer), dialogue d'import, transformations, nettoyage, FR/EN, sombre/clair, mm/pouces. Logo provisoire (tuile sans symbole). |
| Machines, paramètres de coupe, USB | Non commencés : R-002, R-003, R-004. |
| Tests | `cargo test --workspace` : 47 verts ; `cargo clippy` et `cargo fmt --check` propres ; `npm run check` : 0 erreur ; `npm run build` réussi (18/11/2026). |

## Non vérifié

Tout ce qui s'essaie dans un navigateur : l'application n'a pas été ouverte (extension Chrome non connectée). Disposition, import de fichiers réels, gestes, nettoyage.

## Points ouverts

- Licence : GPL v3 reprise de FabOMX, à confirmer.
- Blocs DXF (`INSERT`) et calques : ignorés ou mis à plat.
- Feuille de route : R-001 (A-004 à A-007 à faire), voir [ROADMAP.md](ROADMAP.md).
