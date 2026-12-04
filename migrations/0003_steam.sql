-- Relève Steam : messages privés déjà envoyés, pour ne pas les répéter.

-- Marche à suivre « profil privé » envoyée ; remis à NULL quand le profil redevient public.
ALTER TABLE "SteamPresence" ADD COLUMN "privateNotifiedAt" DATETIME;

-- Dernier message « ton coéquipier est en jeu » envoyé à un abonné, par coéquipier.
CREATE TABLE IF NOT EXISTS "SteamWatchNotice" (
    "guildId" TEXT NOT NULL,
    "watcherId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "notifiedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "watcherId", "userId")
);
