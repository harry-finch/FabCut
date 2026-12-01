---
id: R-003
titre: "Régler les paramètres de coupe"
resume: "Régler les paramètres de coupe (vitesse, force, lame, passes, déport) avec préréglages matières selon la machine, générer et prévisualiser le parcours d'outil, et exporter le fichier GPGL."
statut: livree
cree: 2026-11-18
maj: 2026-12-01
livree: 2026-12-01
---

## But

Passer d'un dessin posé sur le plateau à un parcours de découpe vinyle vérifiable et prêt à envoyer à la machine. L'utilisateur choisit un préréglage matière ou règle directement les paramètres de sa machine, contrôle visuellement l'ordre de coupe et les déplacements lame levée, puis exporte un flux GPGL propre (inspectable ou utilisable même sans liaison USB).

## Inclus

- **Paramètres de coupe validés dans `fabcut-core`** (`cut.rs`) :
  - Paramètres globaux pour le travail : vitesse, force (pression), nombre de passes (1–5), sur-coupe aux fermetures (*overcut*, 0 à 2,0 mm), déport de lame (*blade offset*, 0 à 1,0 mm, avec choix entre compensation matérielle machine ou logicielle), et, sur Cameo 3 uniquement, profondeur de lame (0–10) et choix du porte-outil (chariot 1 ou 2).
  - Validation stricte contre les capacités de la machine active : toute valeur hors domaine (ou NaN/infini) renvoie une erreur à code stable (`cut.speed_out_of_range`, `cut.force_out_of_range`, `cut.passes_out_of_range`, `cut.blade_depth_out_of_range`, `cut.offset_out_of_range`, `cut.overcut_out_of_range`, `cut.tool_unsupported`), jamais corrigée en silence.
- **Préréglages matières** intégrés par machine (ex. Vinyle adhésif standard, Flex thermocollant, Papier / carton léger, Film pochoir), identifiés comme valeurs de départ recommandées et modifiables librement (indiquant « Personnalisé » dès qu'un champ s'écarte du préréglage).
- **Générateur de parcours d'outil dans `fabcut-core`** (`toolpath.rs`) :
  - Assemble tous les dessins posés avec leur matrice affine, aplatit les arcs/cercles avec une tolérance explicite de `0,05 mm` (cohérente avec la résolution GPGL, distincte de `CURVE_TOL = 0,01 mm`).
  - Trie les contours fermés intérieurs avant les contours extérieurs (détection d'inclusion par point-dans-polygone), puis minimise les déplacements lame levée par plus proche voisin depuis l'origine.
  - Applique le nombre de passes et la sur-coupe (*overcut*) en prolongement de fin de boucle sur les contours fermés, et optionnellement la compensation de déport de lame (*drag-knife* logicielle) si activée.
  - Refuse la génération si aucun dessin n'est posé (`toolpath.empty`), si un dessin déborde la surface active (`toolpath.outside_bed`) ou si les paramètres sont invalides.
  - Calcule le bilan exact : nombre de contours, longueur coupée (mm), longueur lame levée (mm), nombre de levées de lame, durée estimée (secondes), et avertissements éventuels (ex. segments minuscules, contours ouverts).
- **Encodeur GPGL déterministe dans `fabcut-core`** (`gpgl.rs`) :
  - Dialecte `gpgl-silhouette` (Silhouette Cameo 3) : initialisation `\x1b\x04`, `FN0`, limites de plateau `\`/`Z`, vitesse `!`, force `FX`, offset `FC`, outil `J`, mouvements `M`/`D` quantifiés à 0,05 mm (20 pas/mm) dans le repère matériel documenté, retour origine `H`.
  - Dialecte `gpgl-graphtec` (Graphtec FC8600-60 / FC9000-75) : sélection outil/condition, vitesse, force, mouvements `M`/`D` à 0,05 mm (20 pas/mm), retour origine `H`.
  - Générateur de **motif de test** (carré 10 × 10 mm avec triangle inscrit, placé près de l'origine) utilisable aussi bien en export GPGL qu'en R-004.
- **Interface (outil « Découpe » dans la palette, raccourci `K`)** :
  - Panneau droit dédié : choix du préréglage matière, champs numériques avec bornes et unités de la machine active, options avancées repliables (*overcut*, *blade offset*, chariot Cameo 3), bilan du parcours et avertissements.
  - Superposition sur le plateau : tracés de coupe, déplacements lame levée en pointillés, repères de début/sens, curseur de simulation pas-à-pas pour suivre le trajet de la lame.
  - Action « Exporter GPGL (.gpgl) » pour sauvegarder le flux brut sur disque (utile pour inspection ou clé USB sur FC9000).
- Traductions FR/EN complètes, jetons CSS de `app.css` uniquement (zéro couleur en dur).

## Hors périmètre

- Réglages différenciés par couleur ou par calque (ex. mi-chair + découpe complète dans un même travail — ajoutable dans un élément ultérieur).
- Marques de repérage optiques (Print & Cut / ARMS).
- Imbrication automatique (*nesting*) et lignes d'échenillage (*weeding boxes*).
- Envoi USB vers la machine (R-004).

## Dépendances

- `R-002` (catalogue de machines et surfaces actives).
- Hypothèses GPGL à valider sur matériel réel lors de R-004 : orientation exacte des axes `(X, Y)` en GPGL sur Silhouette Cameo 3 vs Graphtec FC8600/FC9000, commande AutoBlade (`TF` / manuel) sur Cameo 3, et commandes vitesse/force (`TC1`/`TC3`/`TC5` vs `!`/`FX`) sur FC8600/FC9000. Chaque dialecte est isolé et documenté dans `gpgl.rs` pour ajustement chirurgical après essai réel.

## Critères d'acceptation

- Validation des paramètres : des tests unitaires vérifient chaque code d'erreur stable pour les valeurs hors bornes sur chacune des 3 machines (ex. vitesse 11 refusée sur Cameo 3 mais acceptée sur FC8600-60 ; force 40 refusée sur Cameo 3 mais acceptée sur FC9000-75 ; profondeur de lame refusée ou ignorée explicitement sur Graphtec).
- Invariants géométriques (`cam-geometry` / `cam-validation`) :
  - Sur un anneau (carré 40 mm contenant un carré 10 mm), le contour intérieur est toujours coupé avant le contour extérieur.
  - Toutes les coordonnées émises en GPGL restent dans les bornes `[0, width]` × `[0, height]` de la surface active (sauf erreur `toolpath.outside_bed` renvoyée avant émission).
  - La longueur de coupe d'un carré de 10 mm à 1 passe vaut `40,0 mm ± 0,05 mm` ; à 2 passes `80,0 mm ± 0,05 mm` ; avec `overcut = 0,5 mm` à 1 passe `40,5 mm ± 0,05 mm`.
  - La génération est strictement déterministe (deux appels identiques produisent des octets GPGL identiques).
- Des tests de format GPGL vérifient l'en-tête, les paramètres, la quantification à 20 pas/mm, les déplacements `M`/`D` et la terminaison pour les deux dialectes (`gpgl-silhouette` et `gpgl-graphtec`), ainsi que le motif de test 10 × 10 mm.
- Dans l'interface, l'outil Découpe (`K`) affiche les préréglages, les paramètres de la machine active, l'aperçu du parcours (coupe + lame levée + curseur de simulation), le bilan et permet d'exporter un fichier `.gpgl` non vide.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --all --check`, `cd ui && npm run check` et `cd ui && npm run build` passent sans erreur ni avertissement.

## Vérifications de l'utilisateur

- Ouvrir l'outil Découpe (`K`) sur un dessin réel (avec contours intérieurs et extérieurs), jouer le curseur de simulation et vérifier que l'ordre de coupe (intérieur avant extérieur) et les trajets lame levée sont cohérents.
- Vérifier que les préréglages matières et plages de réglages affichés pour Cameo 3, FC8600-60 et FC9000-75 correspondent à la pratique de l'atelier.
- Exporter un fichier `.gpgl` (et optionnellement le charger sur clé USB sur la FC9000 si disponible) pour contrôler le fichier généré.
