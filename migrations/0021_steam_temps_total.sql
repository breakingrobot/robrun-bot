-- Temps de jeu total relevé sur Steam (IPlayerService/GetOwnedGames), une fois
-- par jour et par membre lié du clan. Seul le dernier relevé est gardé ; le
-- temps mesuré par le bot (sessions de jeu) reste la source des cycles.
CREATE TABLE IF NOT EXISTS "SteamPlaytime" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- Compte relevé : un relevé d'un ancien compte ne compte plus.
    "steamId" TEXT NOT NULL,
    -- Minutes de jeu depuis toujours et sur les 2 dernières semaines ; NULL si privé.
    "totalMinutes" INTEGER,
    "recentMinutes" INTEGER,
    -- 1 : Steam ne renvoie rien, les détails de jeu du profil sont privés.
    "private" BOOLEAN NOT NULL DEFAULT 0,
    -- Dernier relevé réussi ; NULL tant qu'aucun n'a abouti pour ce compte.
    "checkedAt" DATETIME,
    -- Dernier échec depuis le dernier relevé réussi (réponse illisible, erreur
    -- de Steam) : le compte passe en fin de file et sera retenté plus tard.
    "failedAt" DATETIME,
    PRIMARY KEY ("guildId", "userId")
);
