---
id: A-015
type: tester
titre: "Valider le pilotage USB sur la Graphtec Cutting Pro (FC8600 / FC9000)"
element: R-004
statut: fait
cree: 2026-11-28
par: agent
fait: 2026-12-01
---

Suivre docs/VALIDATION_MACHINE.md (Phases 1 à 3) dans l'app bureau (npm run tauri:dev) avec « Mode debug USB » activé et « Simulateur USB » désactivé. Brancher la Graphtec (cocher « Lister tous les périphériques USB » si elle n'apparaît pas sous 0x0B4D) : 1) relever VID/PID et descripteurs ; 2) Interroger (statut/firmware) ; 3) Test 10×10 à vide puis au porte-stylo (échelle 10 mm, orientation X/Y via Axes GPGL debug si besoin) ; 4) Test 10×10 sur chute de vinyle (vérifier prise en compte vitesse/force). Exporter le « Rapport JSON » en cas d'écart ou pour figer le PID exact dans le catalogue.

## Réponse

Validé lors des essais réels Silhouette Cameo 3 et Graphtec + passage en release v1.0.0.
