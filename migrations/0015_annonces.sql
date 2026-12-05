-- Annonces : annonces Steam du jeu (patch notes) publiées dans un salon, sans
-- doublon, avec le résumé facultatif d'un Lead.

CREATE TABLE IF NOT EXISTS "AnnonceConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon de publication ; NULL : module arrêté (l'historique reste).
    "channelId" TEXT,
    -- Réglage du salon (de NULL à un salon) : seules les annonces parues depuis
    -- 24 h avant ce moment sont publiées, les plus anciennes vont à l'historique.
    "enabledAt" DATETIME,
    "updatedAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "Annonce" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Identifiant Steam de l'annonce.
    "gid" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "url" TEXT NOT NULL,
    "author" TEXT NOT NULL,
    -- BBCode Steam tel quel : converti en Markdown à l'affichage.
    "contents" TEXT NOT NULL,
    "publishedAt" DATETIME NOT NULL,
    "fetchedAt" DATETIME NOT NULL,
    -- A_PUBLIER | PUBLIEE | HISTORIQUE (gardée sans message).
    "status" TEXT NOT NULL,
    -- Message publié et son salon (le salon réglé peut changer depuis).
    "channelId" TEXT,
    "messageId" TEXT,
    "postedAt" DATETIME,
    -- Résumé d'un Lead, facultatif.
    "summary" TEXT,
    "summaryById" TEXT,
    "summaryAt" DATETIME
);
-- Une annonce Steam n'entre qu'une fois par serveur : jamais de doublon.
CREATE UNIQUE INDEX IF NOT EXISTS "Annonce_guildId_gid_key" ON "Annonce"("guildId", "gid");
CREATE INDEX IF NOT EXISTS "Annonce_guildId_publishedAt_idx" ON "Annonce"("guildId", "publishedAt");
