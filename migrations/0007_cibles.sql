-- Cibles de raid : bases adverses repérées sur le serveur de jeu d'un cycle,
-- avec leurs captures, leur statut, les votes d'intérêt et l'op qui en est
-- née. Une cible est close au wipe (clôture de son cycle) et reste en galerie.

CREATE TABLE IF NOT EXISTS "CibleConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon forum où chaque cible a sa fiche (un fil par cible).
    "forumId" TEXT,
    -- Fil du panneau dans ce forum (liste des cibles, bouton « Nouvelle cible »).
    "panelThreadId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

CREATE TABLE IF NOT EXISTS "Cible" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Cycle (serveur de jeu) où la base a été repérée.
    "cycleId" TEXT REFERENCES "Cycle"("id") ON DELETE SET NULL,
    "name" TEXT NOT NULL,
    "district" INTEGER NOT NULL,
    "colony" INTEGER NOT NULL,
    -- Numéro de terrain, clan supposé, notes : facultatifs.
    "plot" TEXT,
    "clan" TEXT,
    "notes" TEXT,
    -- REPEREE | PLANIFIEE | RAIDEE | VIDE
    "status" TEXT NOT NULL DEFAULT 'REPEREE',
    -- Op de raid créée à partir de la cible.
    "opId" TEXT REFERENCES "Op"("id") ON DELETE SET NULL,
    -- Conversion en op en cours : réservée avant de créer l'op (deux conversions simultanées n'en créent
    -- qu'une), libérée une fois l'op liée ou refusée ; reprise au bout de dix minutes si abandonnée.
    "opClaimedAt" DATETIME,
    -- Fil de la fiche dans le forum (son premier message porte le même identifiant).
    "threadId" TEXT,
    "createdById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    "updatedById" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL,
    -- Clôture au wipe : la fiche est verrouillée, la cible reste en galerie.
    "closedAt" DATETIME
);
CREATE INDEX IF NOT EXISTS "Cible_guildId_createdAt_idx" ON "Cible"("guildId", "createdAt");
CREATE INDEX IF NOT EXISTS "Cible_open_idx" ON "Cible"("cycleId") WHERE "closedAt" IS NULL;

-- Captures d'une cible (1 à 4), gardées en base : les liens de Discord expirent.
CREATE TABLE IF NOT EXISTS "CibleCapture" (
    "cibleId" TEXT NOT NULL REFERENCES "Cible"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    -- 1 à 4, dans l'ordre d'envoi.
    "position" INTEGER NOT NULL,
    "contentType" TEXT NOT NULL,
    "data" BLOB NOT NULL,
    PRIMARY KEY ("cibleId", "position")
);

-- Vote d'intérêt : un par membre et par cible.
CREATE TABLE IF NOT EXISTS "CibleVote" (
    "cibleId" TEXT NOT NULL REFERENCES "Cible"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "votedAt" DATETIME NOT NULL,
    PRIMARY KEY ("cibleId", "userId")
);
CREATE INDEX IF NOT EXISTS "CibleVote_guildId_userId_idx" ON "CibleVote"("guildId", "userId");
