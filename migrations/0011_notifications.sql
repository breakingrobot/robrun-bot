-- Notifications personnelles : façon d'être prévenu par type (message privé,
-- mention, rien), heures de silence de chaque membre, défauts du staff.
-- Types et façons : codes de `modules::notifications` (`raid`, `dm`…).

-- Défaut du serveur pour un type ; sans ligne : défaut d'usine.
CREATE TABLE IF NOT EXISTS "NotificationDefault" (
    "guildId" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    -- dm | mention | off
    "delivery" TEXT NOT NULL,
    "updatedById" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "kind")
);

-- Choix d'un membre pour un type ; sans ligne : il suit le défaut.
CREATE TABLE IF NOT EXISTS "NotificationChoice" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "delivery" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId", "kind")
);
CREATE INDEX IF NOT EXISTS "NotificationChoice_guildId_kind_idx" ON "NotificationChoice"("guildId", "kind");

-- Heures de silence d'un membre, heure de Paris, en minutes depuis minuit :
-- de "startMinute" (compris) à "endMinute" (exclu), en passant minuit si besoin.
CREATE TABLE IF NOT EXISTS "NotificationQuiet" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "startMinute" INTEGER NOT NULL,
    "endMinute" INTEGER NOT NULL,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);
