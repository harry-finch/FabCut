// Identité de l'application : nom affiché et préfixe des clés de stockage
// local (`fabcut.theme.v1`, `fabcut.section.bed`…).

export const APP_ID = 'fabcut';
export const APP_NAME = 'FabCut';

/** Clé du stockage local, préfixée par l'application. */
export const storageKey = (key: string) => `${APP_ID}.${key}`;
