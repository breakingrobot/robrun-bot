-- Accueil : message de bienvenue à chaque arrivée sur le serveur et message de
-- départ. Concerne tout le monde, clan ou non : rien n'est enregistré au nom
-- des arrivants ni des partants, seuls les réglages du serveur sont rangés ici.

CREATE TABLE IF NOT EXISTS "AccueilConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon des messages de bienvenue ; NULL : pas de message de bienvenue.
    "channelId" TEXT,
    -- Texte d'introduction (texte brut) ; NULL : texte neutre par défaut.
    "text" TEXT,
    -- Image affichée en grand (lien https) ; NULL : pas d'image.
    "imageUrl" TEXT,
    -- Salons cités dans le message ; NULL : non cités.
    "rulesChannelId" TEXT,
    "applyChannelId" TEXT,
    "generalChannelId" TEXT,
    -- Salon des messages de départ ; NULL : salon de bienvenue.
    "leaveChannelId" TEXT,
    -- 0 : aucun message de départ.
    "leaveEnabled" INTEGER NOT NULL DEFAULT 1,
    "updatedAt" DATETIME NOT NULL
);
