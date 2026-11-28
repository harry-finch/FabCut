---
id: A-013
type: tester
titre: "Tester l'application de bureau avec le simulateur et le mode debug USB"
element: R-004
statut: a-faire
cree: 2026-11-28
par: agent
fait:
---

Lancer l'application de bureau (cd ui && npm run tauri:dev). Importer un dessin, passer dans l'outil Découpe (K), activer « Simulateur USB » et « Mode debug USB ». Cliquer Actualiser, Interroger, tester les sondes brutes (Statut, Firmware, Calib), lancer « Test 10×10 » puis « Lancer la découpe » et « Arrêter », et cliquer « Rapport JSON ». Vérifier aussi dans le navigateur (npm run dev) que le message USB bureau s'affiche sans erreur. Répondre si le flux simulateur + debug convient.
