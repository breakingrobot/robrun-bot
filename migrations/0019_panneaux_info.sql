-- Panneaux d'information : règlement, « Besoin d'aide ? » et recrutement, trois
-- messages permanents tenus à jour par le bot, et acceptations du règlement.

CREATE TABLE IF NOT EXISTS "InfoPanel" (
    "guildId" TEXT NOT NULL,
    -- reglement | aide | recrutement (liste dans le code).
    "kind" TEXT NOT NULL,
    -- Salon du panneau et message publié (édité à chaque changement, republié s'il a disparu).
    "channelId" TEXT,
    "messageId" TEXT,
    -- Textes saisis par le staff ; NULL : texte par défaut du bot.
    "title" TEXT,
    "body" TEXT,
    -- Image du panneau (lien https).
    "imageUrl" TEXT,
    "footer" TEXT,
    -- Recrutement : 1 ouvert, 0 fermé (sans effet sur les autres panneaux).
    "isOpen" INTEGER NOT NULL DEFAULT 1,
    -- Dernière modification des textes.
    "updatedBy" TEXT,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "kind")
);

CREATE TABLE IF NOT EXISTS "InfoSettings" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Rôle posé par « J'accepte » sous le règlement ; NULL : l'acceptation est seulement notée.
    "acceptRoleId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

-- « J'accepte » sous le règlement : une ligne par personne, effacée à son départ du serveur.
CREATE TABLE IF NOT EXISTS "InfoAcceptance" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "acceptedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);
