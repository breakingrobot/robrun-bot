-- Ops : événements planifiés du clan (conflits, braquages, raids, défenses),
-- réponses des membres, absences déclarées à l'avance et réglages.

CREATE TABLE IF NOT EXISTS "OpConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du panneau des ops, où chaque op est aussi publiée.
    "channelId" TEXT,
    "panelMessageId" TEXT,
    -- Catégorie des vocaux d'op ; NULL : pas de vocal.
    "voiceCategoryId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "Op" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Cycle dont les équipes servent à la composition ; NULL : hors cycle.
    "cycleId" TEXT REFERENCES "Cycle"("id") ON DELETE SET NULL,
    -- commerce | district | braquage | raid | defense
    "kind" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    -- Effectif visé (3, 6, 12…) ; NULL : libre.
    "size" INTEGER,
    -- Début ; pour un conflit, heure du combat (les phases en découlent).
    "startsAt" DATETIME NOT NULL,
    "createdById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    -- Message de l'op dans le salon des ops et son fil.
    "messageId" TEXT,
    "threadId" TEXT,
    -- Vocal d'op : salon en cours et heure de création (pas recréé s'il est supprimé à la main).
    "voiceChannelId" TEXT,
    "voiceOpenedAt" DATETIME,
    -- Rappels envoyés et dernière phase annoncée.
    "remindedHourAt" DATETIME,
    "remindedQuarterAt" DATETIME,
    "phaseNotified" TEXT,
    -- Clôture : REUSSIE | ECHOUEE | ANNULEE, précision libre (butin, adversaire…).
    "closedAt" DATETIME,
    "closedById" TEXT,
    "outcome" TEXT,
    "resultNote" TEXT
);
CREATE INDEX IF NOT EXISTS "Op_guildId_startsAt_idx" ON "Op"("guildId", "startsAt");
CREATE INDEX IF NOT EXISTS "Op_open_idx" ON "Op"("startsAt") WHERE "closedAt" IS NULL;

CREATE TABLE IF NOT EXISTS "OpResponse" (
    "opId" TEXT NOT NULL REFERENCES "Op"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- PRESENT | RETARD | ABSENT
    "status" TEXT NOT NULL,
    -- 1 : posée d'office par une absence déclarée (retirée avec elle).
    "fromAbsence" INTEGER NOT NULL DEFAULT 0,
    "respondedAt" DATETIME NOT NULL,
    PRIMARY KEY ("opId", "userId")
);
CREATE INDEX IF NOT EXISTS "OpResponse_guildId_userId_idx" ON "OpResponse"("guildId", "userId");

-- Absence déclarée : chaque op de la période compte le membre « Absent ».
CREATE TABLE IF NOT EXISTS "OpAbsence" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- Jours inclus, heure de Paris, au format AAAA-MM-JJ.
    "startsOn" TEXT NOT NULL,
    "endsOn" TEXT NOT NULL,
    "reason" TEXT,
    "createdAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "OpAbsence_guildId_userId_idx" ON "OpAbsence"("guildId", "userId");
