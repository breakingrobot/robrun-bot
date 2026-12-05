-- Minuteurs de production : réglages du serveur (salon du tableau, durées de
-- référence modifiables par le staff), améliorations de chaque joueur, minuteurs.

CREATE TABLE IF NOT EXISTS "TimerConfig" (
    "guildId" TEXT NOT NULL PRIMARY KEY,
    -- Salon du tableau du clan (panneau permanent).
    "channelId" TEXT,
    "panelMessageId" TEXT,
    "updatedAt" DATETIME NOT NULL
);

-- Durée de référence (minutes) ou gain d'amélioration (%), par clé
-- (`culture`, `labo.reacteur2`, `cargo.outil`…). Absente : valeur par défaut du code.
CREATE TABLE IF NOT EXISTS "TimerSetting" (
    "guildId" TEXT NOT NULL,
    "key" TEXT NOT NULL,
    "value" INTEGER NOT NULL,
    "updatedById" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "key")
);

-- Améliorations mémorisées d'un joueur.
CREATE TABLE IF NOT EXISTS "TimerUpgrade" (
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "fan" BOOLEAN NOT NULL DEFAULT 0,
    "pump" BOOLEAN NOT NULL DEFAULT 0,
    "uvLamp" BOOLEAN NOT NULL DEFAULT 0,
    -- Réacteur du labo, 1 à 3.
    "reactor" INTEGER NOT NULL DEFAULT 1,
    -- Outils d'ouverture de cargo, 0 à 3.
    "tools" INTEGER NOT NULL DEFAULT 0,
    "updatedAt" DATETIME NOT NULL,
    PRIMARY KEY ("guildId", "userId")
);

CREATE TABLE IF NOT EXISTS "Timer" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- CULTURE | LABO | CONGELATEUR | CARGO | COFFRE | BLANCHIMENT
    "kind" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "seconds" INTEGER NOT NULL,
    -- Durée saisie à la main : « Relancer » la garde au lieu de la recalculer.
    "custom" BOOLEAN NOT NULL DEFAULT 0,
    "startedAt" DATETIME NOT NULL,
    "dueAt" DATETIME NOT NULL,
    -- Message privé envoyé (ou tenté) : le minuteur est terminé.
    "notifiedAt" DATETIME
);
CREATE INDEX IF NOT EXISTS "Timer_guildId_userId_idx" ON "Timer"("guildId", "userId");
CREATE INDEX IF NOT EXISTS "Timer_due_idx" ON "Timer"("dueAt") WHERE "notifiedAt" IS NULL;
CREATE INDEX IF NOT EXISTS "Timer_notifiedAt_idx" ON "Timer"("notifiedAt") WHERE "notifiedAt" IS NOT NULL;
