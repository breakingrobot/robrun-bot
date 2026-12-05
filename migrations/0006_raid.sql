-- Alerte raid : base de chaque équipe du cycle, alertes avec escalade,
-- défenseurs (« J'arrive »), clôture et réglages.

CREATE TABLE IF NOT EXISTS "RaidConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du panneau des alertes, où chaque alerte est aussi publiée.
    "channelId" TEXT,
    "panelMessageId" TEXT,
    -- Rôle « Défense » que chacun active ou coupe : qui est prévenu.
    "defenseRoleId" TEXT,
    -- Catégorie des vocaux de défense ; NULL : pas de vocal.
    "voiceCategoryId" TEXT,
    -- Anti-abus : minutes sans nouvelle alerte sur une base après une clôture,
    -- alertes lancées par une même personne sur une heure glissante.
    "baseCooldownMinutes" INTEGER NOT NULL DEFAULT 5,
    "hourlyLimit" INTEGER NOT NULL DEFAULT 3,
    "updatedAt" DATETIME NOT NULL
);

-- Base d'une équipe (une par équipe, donc une par cycle) : district, colonie, terrain.
CREATE TABLE IF NOT EXISTS "RaidBase" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "teamId" TEXT NOT NULL UNIQUE REFERENCES "Team"("id") ON DELETE CASCADE,
    "cycleId" TEXT NOT NULL REFERENCES "Cycle"("id") ON DELETE CASCADE,
    "district" INTEGER NOT NULL,
    "colony" INTEGER NOT NULL,
    -- Numéro de terrain : aucune convention connue, texte libre.
    "plot" TEXT NOT NULL,
    "updatedById" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "RaidBase_guildId_cycleId_idx" ON "RaidBase"("guildId", "cycleId");

CREATE TABLE IF NOT EXISTS "RaidAlert" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "cycleId" TEXT REFERENCES "Cycle"("id") ON DELETE SET NULL,
    "baseId" TEXT REFERENCES "RaidBase"("id") ON DELETE SET NULL,
    -- Base et équipe au moment de l'alerte (l'historique survit au wipe).
    "teamName" TEXT NOT NULL,
    "baseLabel" TEXT NOT NULL,
    "raisedById" TEXT NOT NULL,
    "raisedAt" DATETIME NOT NULL,
    -- Défenseurs en jeu prévenus d'abord ; appel au rôle Défense ensuite.
    "warnedCount" INTEGER NOT NULL DEFAULT 0,
    "escalatedAt" DATETIME,
    -- Message de l'alerte dans le salon et vocal de défense.
    "messageId" TEXT,
    "voiceChannelId" TEXT,
    -- Clôture : REPOUSSE | RAIDEE | FAUSSE_ALERTE ; NULL avec "closedById" NULL : close d'office.
    "closedAt" DATETIME,
    "closedById" TEXT,
    "outcome" TEXT,
    "attacker" TEXT
);
CREATE INDEX IF NOT EXISTS "RaidAlert_guildId_raisedAt_idx" ON "RaidAlert"("guildId", "raisedAt");
CREATE INDEX IF NOT EXISTS "RaidAlert_open_idx" ON "RaidAlert"("raisedAt") WHERE "closedAt" IS NULL;
-- Une seule alerte ouverte par base, même si deux membres cliquent ensemble.
CREATE UNIQUE INDEX IF NOT EXISTS "RaidAlert_open_base_idx" ON "RaidAlert"("baseId") WHERE "closedAt" IS NULL;
CREATE INDEX IF NOT EXISTS "RaidAlert_guildId_raisedById_idx" ON "RaidAlert"("guildId", "raisedById", "raisedAt");

-- « J'arrive » : qui vient défendre.
CREATE TABLE IF NOT EXISTS "RaidResponder" (
    "alertId" TEXT NOT NULL REFERENCES "RaidAlert"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "respondedAt" DATETIME NOT NULL,
    PRIMARY KEY ("alertId", "userId")
);
CREATE INDEX IF NOT EXISTS "RaidResponder_guildId_userId_idx" ON "RaidResponder"("guildId", "userId");
