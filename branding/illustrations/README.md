# Illustrations

Figures Hairline de FabCut, dessinées avec la skill `hairline-create` (moteur `kernel.js`, MIT, © Lucas Marques).

## dragknife

- **Concept retenu** (18/11/2026, choisi par l'utilisateur parmi deux : « lame et tracé de découpe ») : le porte-lame d'une découpeuse vinyle au-dessus d'une feuille de vinyle posée sur le tapis quadrillé. La lame traîne derrière l'axe du porte-lame de son offset : à chaque angle vif du motif, la lame reste au coin et l'axe pivote autour, en traçant une petite boucle (la trace de l'axe, en trait moyen). Le pointeur, projeté sur la feuille, choisit le point du motif le plus proche ; la lame y va et la découpe déjà faite (arête vive) la suit. Au repos, la découpe vient de passer le troisième angle.
- **Curseur** : l'offset de lame, exagéré pour se voir (4 à 11).
- **Lecture** : `cut <n>%`, l'avancement le long du motif ; `rest` au repos.
- **Emplacement** : carte du projet dans FabBoard (`figure = "dragknife"` dans `roadmap/projet.toml`). Pas encore dans l'application.
- **Fichiers** : `dragknife.js` (la source), `hairline-dragknife.html` (page d'essai autonome ; `?play=1` lance le parcours). Contrôle : `node ../../.agents/skills/hairline-create/look.mjs dragknife.js --answer 112,60,1.2 --edge 40,32,48 --edge 112,88,48`.
