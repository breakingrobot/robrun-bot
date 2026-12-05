-- Page publique du clan : vitrine facultative du site, lisible sans connexion.
-- Désactivée tant qu'un admin ne l'a pas activée ; rien de sensible n'y est rangé.

CREATE TABLE IF NOT EXISTS "PublicPage" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- 0 : la page renvoie « introuvable », comme si elle n'existait pas.
    "enabled" INTEGER NOT NULL DEFAULT 0,
    -- NULL : nom du serveur Discord.
    "name" TEXT,
    -- Image hébergée par Discord ; NULL : icône du serveur.
    "logoUrl" TEXT,
    -- Texte de présentation (texte brut, paragraphes séparés par une ligne vide).
    "text" TEXT,
    -- Affiche le nombre de membres du clan (jamais leurs noms).
    "showHeadcount" INTEGER NOT NULL DEFAULT 1,
    -- Invitation Discord du bouton « Postuler » ; NULL : pas de bouton.
    "applyUrl" TEXT,
    "updatedBy" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL
);
