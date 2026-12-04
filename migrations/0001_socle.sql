-- Socle : journal du staff, réglages communs, permissions, tickets.
-- Tables et colonnes en camelCase entre guillemets ; tout est borné au serveur ("guildId").

-- Journal des actions du staff (configuration, suppressions, actions forcées…).
CREATE TABLE IF NOT EXISTS "AuditLog" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "guildId" TEXT NOT NULL,
    "actorId" TEXT NOT NULL,
    "actorName" TEXT NOT NULL,
    "action" TEXT NOT NULL,
    "targetId" TEXT,
    "details" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "AuditLog_guildId_createdAt_idx" ON "AuditLog"("guildId", "createdAt");

-- Réglages communs à tout le serveur.
CREATE TABLE IF NOT EXISTS "GuildSettings" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon où publier le journal du staff (NULL : journal seulement sur le site).
    "auditChannelId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

-- Rôles des rangs du clan (Soldat, Lieutenant, Lead) et niveau choisi pour
-- chaque action (sinon le niveau par défaut défini dans le code).
CREATE TABLE IF NOT EXISTS "PermissionConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    "memberRoleId" TEXT,
    "gradeRoleId" TEXT,
    "leadRoleId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "PermissionLevel" (
    "guildId" TEXT NOT NULL,
    -- Clé de l'action, ex. « equipe.gerer ».
    "action" TEXT NOT NULL,
    -- membre | grade | lead | admin
    "level" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "action")
);

-- Prise en charge des tickets (module modmail). Stockée dans la base principale :
-- la base des tickets garde le schéma exact de modmailbot.
CREATE TABLE IF NOT EXISTS "TicketClaim" (
    "threadId" TEXT NOT NULL PRIMARY KEY,
    "staffId" TEXT NOT NULL,
    "staffName" TEXT NOT NULL,
    "claimedAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "TicketClaim_staffId_idx" ON "TicketClaim"("staffId");
