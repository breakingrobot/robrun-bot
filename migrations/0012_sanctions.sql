-- Sanctions : avertissements et notes du staff sur un membre du clan, levées
-- sans jamais être effacées (l'historique reste lisible). Aucune exclusion
-- automatique : le bot compte, le staff décide.

CREATE TABLE IF NOT EXISTS "Sanction" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- Nom du membre au moment de la sanction (l'historique survit à un changement de pseudo).
    "userName" TEXT NOT NULL,
    -- avertissement | note
    "kind" TEXT NOT NULL,
    "reason" TEXT NOT NULL,
    "authorId" TEXT NOT NULL,
    "authorName" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    -- Message privé de l'avertissement : 1 remis, 0 refusé par Discord, NULL pas envoyé (note, ou sans prévenir).
    "notified" INTEGER,
    -- Levée : qui, quand, pourquoi ; NULL tant que la sanction est active.
    "liftedAt" DATETIME,
    "liftedById" TEXT,
    "liftedByName" TEXT,
    "liftReason" TEXT
);
CREATE INDEX IF NOT EXISTS "Sanction_guildId_userId_idx" ON "Sanction"("guildId", "userId", "createdAt");
CREATE INDEX IF NOT EXISTS "Sanction_guildId_createdAt_idx" ON "Sanction"("guildId", "createdAt");

-- Rôle Modo : rôle à part, qui ouvre les sanctions sans passer par les rangs du clan.
CREATE TABLE IF NOT EXISTS "SanctionConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    "modoRoleId" TEXT,
    "updatedAt" DATETIME NOT NULL
);
