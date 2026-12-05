-- Recherche de mates : recherches de groupe par activité, places prises,
-- abonnements par activité et réglages.

CREATE TABLE IF NOT EXISTS "MatesConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du panneau, où chaque recherche est publiée et les abonnés appelés.
    "channelId" TEXT,
    "panelMessageId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "MatesSearch" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Code d'une activité prédéfinie (`modules::mates::ACTIVITIES`).
    "activity" TEXT NOT NULL,
    -- Joueurs voulus, lanceur compris (2 ou 3).
    "size" INTEGER NOT NULL,
    "note" TEXT,
    "hostId" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    -- Groupe complet ; le vocal temporaire s'ouvre à ce moment.
    "filledAt" DATETIME,
    -- Message de la recherche dans le salon et vocal temporaire (suivi par les vocaux).
    "messageId" TEXT,
    "voiceChannelId" TEXT,
    -- Clôture ; "closedById" NULL : close d'office (expirée ou archivée).
    "closedAt" DATETIME,
    "closedById" TEXT
);
CREATE INDEX IF NOT EXISTS "MatesSearch_guildId_createdAt_idx" ON "MatesSearch"("guildId", "createdAt");
CREATE INDEX IF NOT EXISTS "MatesSearch_open_idx" ON "MatesSearch"("createdAt") WHERE "closedAt" IS NULL;

-- Places prises, lanceur compris.
CREATE TABLE IF NOT EXISTS "MatesMember" (
    "searchId" TEXT NOT NULL REFERENCES "MatesSearch"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "joinedAt" DATETIME NOT NULL,
    PRIMARY KEY ("searchId", "userId")
);
CREATE INDEX IF NOT EXISTS "MatesMember_guildId_userId_idx" ON "MatesMember"("guildId", "userId");

-- Abonnement d'un membre à une activité : appelé à chaque nouvelle recherche.
CREATE TABLE IF NOT EXISTS "MatesSubscription" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "activity" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId", "activity")
);
CREATE INDEX IF NOT EXISTS "MatesSubscription_guildId_activity_idx" ON "MatesSubscription"("guildId", "activity");
