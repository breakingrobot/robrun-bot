-- Bons plans : astuces proposées par les membres, validées par le staff,
-- classées par catégorie et par votes.

CREATE TABLE IF NOT EXISTS "BonPlanConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du panneau des bons plans.
    "channelId" TEXT,
    "panelMessageId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "BonPlan" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    -- argent | braquage | base | combat | astuce (liste dans le code).
    "category" TEXT NOT NULL,
    -- Illustration ou source, https.
    "link" TEXT,
    -- EN_ATTENTE | VALIDE | REFUSE | RETIRE.
    "status" TEXT NOT NULL DEFAULT 'EN_ATTENTE',
    "authorId" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    -- Dernière décision du staff (validation, refus, retrait) et son motif.
    "reviewedById" TEXT,
    "reviewedAt" DATETIME,
    "reviewNote" TEXT
);
CREATE INDEX IF NOT EXISTS "BonPlan_guildId_status_idx" ON "BonPlan"("guildId", "status");
CREATE INDEX IF NOT EXISTS "BonPlan_guildId_authorId_idx" ON "BonPlan"("guildId", "authorId");

-- Vote « utile » : un par membre et par bon plan.
CREATE TABLE IF NOT EXISTS "BonPlanVote" (
    "planId" TEXT NOT NULL REFERENCES "BonPlan"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "votedAt" DATETIME NOT NULL,
    PRIMARY KEY ("planId", "userId")
);
CREATE INDEX IF NOT EXISTS "BonPlanVote_guildId_userId_idx" ON "BonPlanVote"("guildId", "userId");
