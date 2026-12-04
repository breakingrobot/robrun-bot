-- Lot 1 : liaison Steam et présence en jeu, cycles, équipes, vocaux.

-- Compte Steam d'un membre. Une liaison par membre et par serveur ; un même
-- compte Steam ne sert qu'à un membre.
CREATE TABLE IF NOT EXISTS "SteamLink" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- SteamID64.
    "steamId" TEXT NOT NULL,
    "personaName" TEXT,
    "avatarUrl" TEXT,
    -- 1 : prouvée par la connexion Steam ; 0 : saisie par le staff.
    "verified" BOOLEAN NOT NULL DEFAULT 0,
    -- 1 : lien masqué aux autres membres (le staff le voit toujours).
    "hidden" BOOLEAN NOT NULL DEFAULT 0,
    "linkedById" TEXT NOT NULL,
    "linkedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);
CREATE UNIQUE INDEX IF NOT EXISTS "SteamLink_guildId_steamId_key" ON "SteamLink"("guildId", "steamId");

-- Dernier état vu de chaque membre lié.
CREATE TABLE IF NOT EXISTS "SteamPresence" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- ingame | other | online | offline | private
    "state" TEXT NOT NULL,
    -- Autre jeu en cours (état « other »).
    "gameName" TEXT,
    -- Depuis quand le membre est dans cet état.
    "since" DATETIME NOT NULL,
    "checkedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);

-- Sessions de jeu sur ROB RUN. "endedAt" NULL : session en cours ; "lastSeenAt"
-- borne une session restée ouverte après un arrêt du bot.
CREATE TABLE IF NOT EXISTS "PlaySession" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "startedAt" DATETIME NOT NULL,
    "lastSeenAt" DATETIME NOT NULL,
    "endedAt" DATETIME
);
CREATE INDEX IF NOT EXISTS "PlaySession_guildId_startedAt_idx" ON "PlaySession"("guildId", "startedAt");
CREATE INDEX IF NOT EXISTS "PlaySession_guildId_userId_idx" ON "PlaySession"("guildId", "userId");

-- Accueil Steam en message privé : premier envoi et relances.
CREATE TABLE IF NOT EXISTS "SteamWelcome" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "firstSentAt" DATETIME NOT NULL,
    "lastSentAt" DATETIME NOT NULL,
    "sentCount" INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY ("guildId", "userId")
);

CREATE TABLE IF NOT EXISTS "SteamConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Panneau « Qui est en jeu ».
    "presenceChannelId" TEXT,
    "presenceMessageId" TEXT,
    -- Panneau « Lier ton compte Steam ».
    "linkChannelId" TEXT,
    "linkMessageId" TEXT,
    -- Accueil et relances en message privé.
    "welcome" BOOLEAN NOT NULL DEFAULT 1,
    "updatedAt" DATETIME NOT NULL
);

-- Abonnement « préviens-moi quand mon équipe se connecte ».
CREATE TABLE IF NOT EXISTS "SteamWatch" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);

-- Cycle : les 7 jours du clan sur un serveur de jeu, jusqu'au wipe.
CREATE TABLE IF NOT EXISTS "Cycle" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Identifiant du serveur de jeu, forme canonique « EU-0 1810 ».
    "serverId" TEXT NOT NULL,
    "serverName" TEXT,
    "openedAt" DATETIME NOT NULL,
    "wipeAt" DATETIME NOT NULL,
    -- calcul (ouverture + 7 jours) | estimation (robrunstatus.com) | manuel
    "wipeSource" TEXT NOT NULL,
    "createdById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    -- Rappels déjà envoyés et bilan publié.
    "remindedDayAt" DATETIME,
    "remindedHourAt" DATETIME,
    "closedAt" DATETIME
);
CREATE INDEX IF NOT EXISTS "Cycle_guildId_wipeAt_idx" ON "Cycle"("guildId", "wipeAt");
-- Un seul cycle en cours par serveur de jeu.
CREATE UNIQUE INDEX IF NOT EXISTS "Cycle_active_key" ON "Cycle"("guildId", "serverId") WHERE "closedAt" IS NULL;

-- Objectif du jour (1 à 7) affiché sur la frise du cycle.
CREATE TABLE IF NOT EXISTS "CycleGoal" (
    "guildId" TEXT NOT NULL,
    "day" INTEGER NOT NULL,
    "text" TEXT NOT NULL,
    PRIMARY KEY ("guildId", "day")
);

-- Vote du prochain serveur de jeu : propositions et voix (une par membre).
CREATE TABLE IF NOT EXISTS "CycleProposal" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "serverId" TEXT NOT NULL,
    "serverName" TEXT,
    "proposedById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS "CycleProposal_guildId_serverId_key" ON "CycleProposal"("guildId", "serverId");

CREATE TABLE IF NOT EXISTS "CycleVote" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "proposalId" TEXT NOT NULL REFERENCES "CycleProposal"("id") ON DELETE CASCADE,
    PRIMARY KEY ("guildId", "userId")
);

CREATE TABLE IF NOT EXISTS "CycleConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Panneau « Serveur du clan ».
    "panelChannelId" TEXT,
    "panelMessageId" TEXT,
    -- Rappels de wipe et bilan.
    "announceChannelId" TEXT,
    "announceRoleId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

-- Équipe d'un cycle.
CREATE TABLE IF NOT EXISTS "Team" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "cycleId" TEXT NOT NULL REFERENCES "Cycle"("id") ON DELETE CASCADE,
    "name" TEXT NOT NULL,
    "color" INTEGER,
    "captainId" TEXT NOT NULL,
    "voiceChannelId" TEXT,
    "threadId" TEXT,
    "createdAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "Team_guildId_cycleId_idx" ON "Team"("guildId", "cycleId");
CREATE UNIQUE INDEX IF NOT EXISTS "Team_cycleId_name_key" ON "Team"("cycleId", "name" COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS "TeamMember" (
    "teamId" TEXT NOT NULL REFERENCES "Team"("id") ON DELETE CASCADE,
    "userId" TEXT NOT NULL,
    -- Copie du cycle de l'équipe : garantit un seul poste de titulaire par cycle.
    "cycleId" TEXT NOT NULL,
    -- TITULAIRE | REMPLACANT
    "role" TEXT NOT NULL,
    "joinedAt" DATETIME NOT NULL,
    PRIMARY KEY ("teamId", "userId")
);
CREATE UNIQUE INDEX IF NOT EXISTS "TeamMember_titulaire_key" ON "TeamMember"("cycleId", "userId") WHERE "role" = 'TITULAIRE';
CREATE INDEX IF NOT EXISTS "TeamMember_userId_idx" ON "TeamMember"("userId");

-- Réserve du clan : membres sans équipe, disponibles pour remplacer.
CREATE TABLE IF NOT EXISTS "TeamReserve" (
    "cycleId" TEXT NOT NULL REFERENCES "Cycle"("id") ON DELETE CASCADE,
    "userId" TEXT NOT NULL,
    "joinedAt" DATETIME NOT NULL,
    PRIMARY KEY ("cycleId", "userId")
);

-- Créneau horaire habituel d'un membre (texte libre court : « 21 h - 1 h »).
CREATE TABLE IF NOT EXISTS "MemberSlot" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "slot" TEXT NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);

CREATE TABLE IF NOT EXISTS "TeamConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Panneau des équipes.
    "panelChannelId" TEXT,
    "panelMessageId" TEXT,
    -- Catégorie des vocaux d'équipe ; NULL : pas de vocal automatique.
    "voiceCategoryId" TEXT,
    -- Salon dont les fils privés servent de fil d'équipe ; NULL : pas de fil.
    "threadChannelId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

-- Vocaux à la demande : salon d'entrée et catégorie où ils sont créés.
CREATE TABLE IF NOT EXISTS "VoiceConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    "hubChannelId" TEXT,
    "categoryId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

-- Vocaux créés par le bot, supprimés quand ils se vident.
CREATE TABLE IF NOT EXISTS "VoiceRoom" (
    "channelId" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "ownerId" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL
);
