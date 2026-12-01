---
id: R-002
titre: "Définir les machines"
resume: "Déclarer les machines (Silhouette Cameo 3, Graphtec FC8600-60 et FC9000-75) : surfaces de coupe, supports (tapis ou rouleau), plages de paramètres et sélection dans l'interface."
statut: livree
cree: 2026-11-18
maj: 2026-12-01
livree: 2026-12-01
---

## But

Remplacer la surface provisoire unique (305 × 305 mm) par les vraies découpeuses vinyle ciblées. L'utilisateur choisit sa machine et son support (tapis ou rouleau) dans FabCut ; le plateau, la grille, les limites de débord et les plages de paramètres s'adaptent immédiatement, sans valeur inventée ni correction silencieuse.

## Inclus

- Catalogue de machines prédéfinies dans `fabcut-core` (`machine.rs`), pur et déterministe :
  - **Silhouette Cameo 3** (`silhouette-cameo-3`) : largeur utile 305 mm (12 po) ; supports au choix : tapis 12 × 12 po (305 × 305 mm, défaut), tapis 12 × 24 po (305 × 610 mm), rouleau sans tapis (longueur réglable de 100 à 3 000 mm, défaut 600 mm) ; 2 porte-outils (chariot 1 et 2), vitesse 1–10, force 1–33, profondeur de lame 0–10, résolution 0,05 mm, dialecte `gpgl-silhouette`, VID USB `0x0B4D` / PID `0x112F`.
  - **Graphtec FC8600-60** (`graphtec-fc8600-60`) : alimentation rouleau, largeur utile réglable de 50 à 610 mm (défaut 610 mm), longueur réglable de 100 à 5 000 mm (défaut 600 mm) ; 1 porte-outil, vitesse 1–30, force 1–48, résolution 0,05 mm, dialecte `gpgl-graphtec`, VID USB `0x0B4D`.
  - **Graphtec FC9000-75** (`graphtec-fc9000-75`) : alimentation rouleau, largeur utile réglable de 50 à 762 mm (défaut 762 mm), longueur réglable de 100 à 5 000 mm (défaut 600 mm) ; 1 porte-outil, vitesse 1–30, force 1–48, résolution 0,05 mm, dialecte `gpgl-graphtec`, VID USB `0x0B4D`.
- Configuration active de plateau (`BedConfig` : identifiant machine, support choisi, largeur et longueur utiles en mm) validée dans le moteur : un identifiant inconnu, un support incompatible ou une dimension hors bornes de la machine renvoie une erreur à code stable (`machine.unknown`, `machine.media_unsupported`, `machine.size_out_of_range`).
- Pont WASM mis à jour : exposition du catalogue complet des machines, configuration de la machine/surface active, et prise en compte de la surface active dans `inspect`, `place` et `clean_apply`.
- Interface dans l'inspecteur droit (section Machine / Surface) : sélecteur de machine, choix du support (tapis/rouleau sur Cameo 3) et champs numériques de largeur/longueur lorsqu'ils sont réglables (mm ou pouces selon l'affichage, bornes visibles, refus sans correction silencieuse).
- Mémorisation de la machine et du support choisis sur le poste (`localStorage`) ; changement de machine ou de support met à jour le plateau, la grille, le recadrage (`F`) et recalcule les avertissements de débord de tous les dessins déjà posés.
- Traductions complètes FR (`fr.ts`) et EN (`en.ts`), zéro couleur en dur.

## Hors périmètre

- Création ou édition libre de profils de machines personnalisées par l'utilisateur (hors réglage de la laize et longueur du rouleau dans les bornes de la machine choisie).
- Modèles grande laize (130 / 140 / 160 cm) ou gamme CE6000/CE7000 (ajoutables ensuite dans le même catalogue).
- Lecture automatique de la largeur entre galets presseurs par USB (relève de R-004 ou d'une suite ultérieure).
- Paramètres de coupe effectifs, préréglages matières et génération de parcours (R-003).
- Communication USB (R-004).

## Dépendances

- `R-001` (livrée).
- Hypothèse à vérifier lors des tests machine (R-004) : les plages exactes de vitesse/force GPGL des Graphtec FC8600-60 / FC9000-75 (1–30 et 1–48) et les dimensions utiles exactes sous galets sont issues des fiches constructeur et devront être confirmées sur les machines réelles.

## Critères d'acceptation

- `fabcut-core` expose les 3 machines (`silhouette-cameo-3`, `graphtec-fc8600-60`, `graphtec-fc9000-75`) avec leurs supports, dimensions et plages de capacités ; l'ancienne surface provisoire `DEFAULT_BED` est remplacée.
- Des tests unitaires prouvent : résolution des dimensions par support (Cameo 3 tapis 12×12 = 305×305 mm, tapis 12×24 = 305×610 mm, rouleau jusqu'à 3 000 mm ; FC8600-60 jusqu'à 610 mm ; FC9000-75 jusqu'à 762 mm) et refus avec code stable pour une machine inconnue ou une largeur/longueur hors bornes (ex. 700 mm sur FC8600-60, 0 mm, NaN).
- Un dessin de 400 × 200 mm signale un débord sur Silhouette Cameo 3 (305 × 305 mm) et cesse de le signaler dès qu'on bascule sur Graphtec FC8600-60 (610 × 600 mm) ou FC9000-75 (762 × 600 mm).
- Le choix de machine et de support est conservé après rechargement de la page.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --all --check`, `cd ui && npm run check` et `cd ui && npm run build` passent sans erreur ni avertissement.
- `en.ts` possède exactement les mêmes clés que `fr.ts` ; aucune couleur en dur dans les composants.

## Vérifications de l'utilisateur

- Changer de machine (Cameo 3 avec tapis 12×12", tapis 12×24", rouleau ; FC8600-60 ; FC9000-75) dans l'interface et confirmer que les dimensions affichées, la grille et le signalement de débord correspondent aux machines de l'atelier.
- Vérifier que les bornes de largeur/longueur et les libellés FR/EN conviennent à l'usage quotidien au fablab.
