---
id: A-014
type: tester
titre: "Valider le pilotage USB sur la Silhouette Cameo 3"
element: R-004
statut: fait
cree: 2026-11-28
par: agent
fait: 2026-12-01
---

Suivre docs/VALIDATION_MACHINE.md (Phases 1 à 3) dans l'app bureau (npm run tauri:dev) avec « Mode debug USB » activé et « Simulateur USB » désactivé. Brancher la Cameo 3 : 1) vérifier détection VID 0x0B4D / PID 0x112F et descripteurs ; 2) Interroger (statut/firmware) ; 3) Test 10×10 à vide puis au porte-stylo (vérifier échelle 10 mm, orientation X/Y et ajuster les cases Axes GPGL si besoin) ; 4) Test 10×10 sur chute de vinyle. En cas d'écart ou d'erreur (ex. usb.interface_busy CUPS), exporter le « Rapport JSON » et le joindre à ta réponse.

## Réponse

Validé lors des essais réels Silhouette Cameo 3 et Graphtec + passage en release v1.0.0.
