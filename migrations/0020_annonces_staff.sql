-- Annonces du staff : historique des annonces libres publiées par le bot
-- (`/annonces publier` ou le site), affiché sur la page Annonces.

CREATE TABLE IF NOT EXISTS "AnnonceStaff" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Salon et message publiés.
    "channelId" TEXT NOT NULL,
    "messageId" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    -- Texte de l'embed (Markdown Discord).
    "text" TEXT NOT NULL,
    -- Couleur du bandeau (0xRRGGBB).
    "color" INTEGER NOT NULL,
    "imageUrl" TEXT,
    -- aucune | here | everyone | identifiant du rôle mentionné.
    "mention" TEXT NOT NULL,
    -- Membre du staff qui l'a publiée.
    "authorId" TEXT NOT NULL,
    "postedAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "AnnonceStaff_guildId_postedAt_idx" ON "AnnonceStaff"("guildId", "postedAt");
