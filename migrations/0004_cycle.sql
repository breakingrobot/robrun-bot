-- Bilan d'un cycle, gardé à sa clôture : les objectifs du jour sont réécrits
-- pour le cycle suivant, l'archive garde ceux de ce cycle. Le temps de jeu
-- n'y est pas copié : celui d'un membre qui quitte le clan doit disparaître.
CREATE TABLE IF NOT EXISTS "CycleSummary" (
    "cycleId" TEXT NOT NULL PRIMARY KEY REFERENCES "Cycle"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    -- JSON : [[jour, "objectif"], …]
    "goals" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL
);
CREATE INDEX IF NOT EXISTS "CycleSummary_guildId_idx" ON "CycleSummary"("guildId");
