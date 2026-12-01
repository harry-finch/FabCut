---
id: R-004
titre: "Piloter la machine par USB"
resume: "Emballer FabCut en application de bureau Tauri v2 avec transport USB natif Rust (nusb) pour détecter, interroger et piloter les découpeuses (Silhouette Cameo 3, Graphtec FC8600/FC9000), avec simulateur et protocole d'essai matériel prêt."
statut: livree
cree: 2026-11-18
maj: 2026-12-01
livree: 2026-12-01
---

## But

Envoyer directement les parcours GPGL de FabCut vers la Silhouette Cameo 3 ou la Graphtec Cutting Pro (FC8600-60 / FC9000-75) par câble USB, sans dépendre des restrictions WebUSB du navigateur sur macOS. L'utilisateur lance l'application de bureau, voit sa machine détectée, peut exécuter une coupe de test 10 × 10 mm, lancer un travail avec barre de progression, l'arrêter proprement et consulter un journal de diagnostic en cas d'ajustement nécessaire lors des premiers essais.

## Inclus

- **Application de bureau Tauri v2** dans `crates/fabcut-desktop` (déjà exclu du workspace moteur dans `Cargo.toml` pour garder `cargo test --workspace` indépendant de `ui/dist`) :
  - Charge l'interface Svelte 5 (`ui/dist` en production, `http://localhost:5173` en développement via `npm run tauri:dev`).
  - L'interface reste utilisable dans un navigateur classique (`npm run dev`) : en mode web, la partie USB s'affiche clairement comme réservée à l'application de bureau, tandis que l'édition, la simulation et l'export `.gpgl` fonctionnent normalement.
- **Couche USB native Rust (`crates/fabcut-usb` ou module dédié dans `fabcut-desktop`) basée sur `nusb`** :
  - Découverte des périphériques USB Graphtec/Silhouette (`VID = 0x0B4D`), identification automatique de la Silhouette Cameo 3 (`PID = 0x112F`) et des Graphtec FC8600/FC9000 (par PID connu ou chaîne produit USB, avec affichage brut VID/PID/nom produit pour les modèles non encore recensés).
  - Trait de transport abstrait (`UsbTransport`) permettant deux implémentations :
    1. `NusbTransport` : ouverture du périphérique, sélection/réclamation de l'interface Bulk OUT / Bulk IN, envoi par paquets (ex. 4 Kio) avec remontée d'avancement en temps réel, interrogation de statut (`\x1b\x05`), et arrêt/annulation propre (`Cancel` → fin d'envoi + commande d'arrêt/reset).
    2. `MockTransport` (mode simulateur intégré) : simule une Cameo 3 ou une FC8600-60/FC9000-75 branchée, répond au statut, simule l'avancement paquet par paquet, supporte l'annulation et enregistre la trame GPGL exacte reçue pour inspection.
  - Erreurs explicites à codes stables (`usb.not_found`, `usb.permission_denied`, `usb.interface_busy`, `usb.disconnected`, `usb.write_failed`, `usb.cancelled`, `usb.desktop_required`).
- **Commandes Tauri et interface de pilotage** (panneau Machine / Découpe) :
  - Liste des découpeuses détectées + bouton Actualiser, bascule « Simulateur USB » (pour tester l'ensemble du parcours sans machine branchée), indicateur d'état (`déconnectée`, `prête`, `découpe en cours`, `annulée`, `erreur`).
  - **Interroger la machine** : vérifie la liaison USB et affiche les infos brutes (VID, PID, nom produit, numéro de série, réponse de statut/firmware).
  - **Coupe de test (10 × 10 mm)** : envoie le motif de test généré par `fabcut-core` avec les paramètres courants.
  - **Lancer la découpe** : confirme machine + paramètres + avertissements éventuels, envoie le flux GPGL avec barre de progression (octets / pourcentage) et bouton **Arrêter**.
  - **Diagnostic & mode debug USB dédié** (pour préparer et fiabiliser les futurs essais machine) :
    - Bascule **Mode debug USB** dans l'interface : énumération détaillée des périphériques USB (filtre `0x0B4D` ou tous les périphériques USB), avec descripteurs complets (VID, PID, fabricant, produit, numéro de série, interfaces, classes et adresses des endpoints Bulk IN / Bulk OUT).
    - **Trace TX/RX horodatée** en ASCII et hexadécimal pour chaque paquet envoyé et chaque réponse reçue (avec taille, durée et code d'erreur système éventuel).
    - **Console de commandes brutes** (boutons de sondes sûres sans mouvement : statut `\x1b\x05`, firmware `FG\x03`, calibration `TB71\x03`, init `\x1b\x04`, et champ de commande libre en mode debug) affichant la réponse brute en ASCII + hex.
    - Réglages de diagnostic de transport (taille de paquet USB, délai inter-paquets) pour tester sans recompiler en cas de problème de tampon sur une machine.
    - **Export du rapport de debug** (`.txt` / `.json`) contenant descripteurs USB, configuration machine/coupe, flux GPGL exact et journal TX/RX complet.
- **Protocole de validation matérielle préparé** (`docs/VALIDATION_MACHINE.md` ou guide intégré aux actions FabBoard) :
  - Procédure progressive sûre (1. détection USB seule → 2. interrogation statut/VID/PID → 3. test à vide sans lame ou au porte-stylo → 4. coupe de test 10 × 10 mm → 5. vérification des dimensions et orientation des axes → 6. découpe réelle).
- Traductions FR/EN complètes, zéro couleur en dur, scripts npm/Cargo documentés dans `README.md` et `AGENTS.md`.

## Hors périmètre

- Pilotage par Ethernet / réseau ou port série RS-232C.
- Pilote Bluetooth (Cameo 3 Bluetooth).
- Signature macOS, notarisation Apple et installateur `.dmg` distribué (empaquetage local de développement uniquement à ce stade).
- Lecture optique des repères Print & Cut / ARMS.

## Dépendances

- `R-002` (modèles de machines et identifiants USB) et `R-003` (générateur de parcours et encodeur GPGL).
- Accès physique ultérieur aux machines (Silhouette Cameo 3, Graphtec FC8600/FC9000) pour les tests matériels finaux : le développement est mené jusqu'au statut `a-tester` grâce au `MockTransport` et à des tests unitaires/d'intégration complets, avec un protocole et un journal de diagnostic prêts pour le jour des essais.

## Critères d'acceptation

- `crates/fabcut-desktop` compile proprement (`cargo check` et `cargo test` dédiés sur le crate desktop) et l'interface web continue de se compiler (`cd ui && npm run check && npm run build`) et de tourner seule (`npm run dev`).
- Les tests automatisés sur le transport USB (via `MockTransport`) prouvent : découverte/filtrage VID `0x0B4D`, envoi complet d'un flux GPGL découpé en paquets avec progression monotone 0 → 100 %, annulation en cours d'envoi laissant la machine dans un état sûr, propagation exacte des codes d'erreur stables, et intégrité octet-pour-octet entre le flux généré par `fabcut-core` et la trame reçue par le transport.
- En mode simulateur dans l'application, l'utilisateur peut : détecter la machine simulée, interroger son statut, lancer la coupe de test 10 × 10 mm, lancer une découpe complète avec barre de progression, l'annuler en cours de route, et exporter le journal de diagnostic + le flux GPGL.
- En mode navigateur (`npm run dev`), l'interface ne plante pas et informe clairement que la liaison USB directe nécessite l'application de bureau, tout en laissant l'export `.gpgl` actif.
- Le guide d'essai matériel progressif existe et couvre la vérification d'orientation des axes, de l'échelle, de la force/vitesse et de la récupération du journal de diagnostic.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --all --check`, `cargo test --manifest-path crates/fabcut-desktop/Cargo.toml`, `cd ui && npm run check` et `cd ui && npm run build` passent sans erreur ni avertissement.

## Vérifications de l'utilisateur

- Lancer l'application de bureau localement et dérouler le flux complet avec le simulateur USB (détection, coupe de test, envoi, annulation, export du diagnostic).
- Brancher la Silhouette Cameo 3 en USB : vérifier la détection (VID `0x0B4D` / PID `0x112F`), le statut, un tracé à vide ou au stylo (orientation des axes et dimensions), puis une coupe de test 10 × 10 mm sur vinyle.
- Brancher la Graphtec Cutting Pro (FC8600-60 ou FC9000-75) en USB : relever VID/PID détectés dans le diagnostic, vérifier le statut, un tracé à vide ou au stylo (orientation des axes et dimensions), puis une coupe de test 10 × 10 mm sur vinyle.
