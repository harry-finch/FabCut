# Protocole de validation matérielle — FabCut (R-004)

Ce guide prépare les essais progressifs sur **Silhouette Cameo 3** et **Graphtec Cutting Pro (FC8600-60 / FC9000-75)** dès que tu auras accès aux machines. Chaque étape augmente progressivement le risque (d'abord sans mouvement, puis sans lame, puis sur chute) et explique comment exploiter le **mode debug USB** pour diagnostiquer tout écart.

---

## Prérequis et lancement

```sh
# Depuis la racine du dépôt :
cd ui
npm run tauri:dev      # lance l'application de bureau Tauri v2 + USB natif Rust (nusb)
```

> Le mode navigateur (`npm run dev`, `http://localhost:5173`) reste utilisable pour préparer les dessins, simuler le parcours et exporter des fichiers `.gpgl`, mais la liaison USB directe passe uniquement par l'application de bureau.

---

## Phase 0 — Vérification sans machine (simulateur USB)

Avant même de brancher un câble :
1. Ouvrir FabCut en mode bureau (`npm run tauri:dev`), importer un dessin simple (ex. carré avec trou) et passer dans l'outil **Découpe (`K`)**.
2. Dans la section **Pilotage USB**, activer **Simulateur USB** puis **Mode debug USB**.
3. Cliquer **Actualiser** : vérifier l'apparition des 3 machines simulées (`Silhouette Cameo 3`, `Graphtec FC8600-60`, `Graphtec FC9000-75`).
4. Cliquer **Interroger la machine** : vérifier le statut (`0<ETX>`), le firmware simulé et l'affichage des descripteurs (interface `0`, classe `0x07`, endpoints Bulk OUT / Bulk IN).
5. Tester la **Console brute** (`Statut \x1b\x05`, `Firmware FG`, `Calib TB71`), puis **Coupe de test (10 × 10 mm)**, puis **Lancer la découpe** et **Arrêter**.
6. Cliquer **Exporter rapport de debug (.json)** et vérifier que le fichier contient les descripteurs, le flux GPGL et le journal TX/RX.

---

## Phase 1 — Détection USB seule (sans mouvement)

Pour chaque machine (**Silhouette Cameo 3**, puis **Graphtec FC8600-60 / FC9000-75**) :
1. Désactiver **Simulateur USB** et activer **Mode debug USB**.
2. Brancher la machine en USB, l'allumer, puis cliquer **Actualiser**.
3. **Si la machine n'apparaît pas** : cocher **Lister tous les périphériques USB (hors 0x0B4D)** et noter son `VID`, son `PID` et son nom produit.
4. Cliquer **Interroger la machine**.
   - **Cas fréquent sur macOS (`usb.interface_busy`)** : macOS (CUPS / `IOUSBPrinterClass`) peut monopoliser l'interface imprimante `0x07`. Dans ce cas, ouvrir *Réglages Système → Imprimantes et scanners*, supprimer la file d'impression de la découpeuse si elle y figure, débrancher/rebrancher le câble USB et réessayer.
5. Noter ou exporter le rapport de debug JSON :
   - `VID` / `PID` réels (notamment le PID exact de ta Graphtec FC8600/FC9000).
   - Numéro d'interface, adresse `Bulk OUT` et `Bulk IN`, `max_packet_size`.
   - Réponses brutes de `\x1b\x05` (statut) et `FG\x03` (firmware).

---

## Phase 2 — Test à vide puis au porte-stylo (orientation et échelle)

**Avant toute lame**, charger une feuille A4 sur tapis (Cameo 3) ou un papier de brouillon (Graphtec) :
1. **D'abord sans porte-outil (ou lame rentrée à 0)** : cliquer **Coupe de test (10 × 10 mm)** avec une vitesse basse (`2`–`4`). Vérifier que le chariot bouge doucement dans les limites du support et revient en fin de cycle (`H`). Garder la main prête sur le bouton **Arrêter** (et sur le bouton physique de la machine).
2. **Ensuite avec un porte-stylo / feutre** : relancer **Coupe de test (10 × 10 mm)** et vérifier sur le papier :
   - **Ordre de tracé** : le triangle inscrit (6 × 6 mm) est tracé **avant** le carré extérieur (10 × 10 mm).
   - **Dimensions exactes** : le carré mesure bien `10,0 mm × 10,0 mm` (valide le pas `0,05 mm` = 20 pas/mm).
   - **Orientation des axes** : si le dessin est tourné de 90° ou en miroir par rapport au plateau affiché dans FabCut, utiliser la section **Correspondance d'axes GPGL** du **Mode debug USB** (`Permuter X/Y`, `Inverser X`, `Inverser Y`) pour trouver la bonne combinaison **sans recompiler**, puis la noter dans le rapport de debug pour la fixer comme défaut du dialecte.

---

## Phase 3 — Coupe de test sur chute de vinyle

1. Remettre la lame et choisir le préréglage **Vinyle adhésif standard** (ou régler vitesse / force / profondeur de lame).
2. Lancer **Coupe de test (10 × 10 mm)** sur une chute de vinyle :
   - Vérifier que les commandes de vitesse et de force sont bien prises en compte par la machine (observer la vitesse réelle et la profondeur de découpe dans le liner).
   - Sur **Graphtec FC8600 / FC9000**, si la vitesse/force du panneau machine ne change pas, utiliser la console brute en mode debug pour vérifier si la machine attend `!{v}` / `FX{f}` ou `TC1`/`TC3`/`TC5` (et exporter le rapport de debug).
   - Vérifier l'échenillage du triangle dans le carré (ajuster `overcut` / `blade_offset` si un coin accroche).

---

## Phase 4 — En cas de problème : quoi remonter

Cliquer **Exporter rapport de debug (.json)** dans le panneau USB et joindre le fichier (ou son contenu) dans ta réponse à l'action FabBoard correspondante. Il regroupe automatiquement :
- Les descripteurs USB bruts (VID, PID, interfaces, endpoints).
- Les paramètres machine, coupe et correspondance d'axes actifs.
- Le journal TX/RX horodaté (ASCII + hexadécimal) et les codes d'erreur exacts.
- L'aperçu du flux GPGL envoyé.
