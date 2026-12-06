-- Stats et classements : panneau permanent des classements dans un salon
-- (`/config stats salon:#…`), édité en place et republié s'il disparaît.

CREATE TABLE IF NOT EXISTS "StatsConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du panneau ; NULL : pas de panneau (`/config stats arreter:true`).
    "channelId" TEXT,
    -- Message du panneau publié dans ce salon.
    "panelMessageId" TEXT,
    "updatedAt" DATETIME NOT NULL
);
