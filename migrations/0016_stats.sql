-- Stats et classements : années de prison déclarées par les membres. Le reste
-- (temps de jeu, assiduité, défenses, résultats) est calculé à partir des
-- tables des autres modules ; les distinctions de fin de cycle aussi.

-- Une déclaration par membre et par cycle ; 0 an : pas de ligne.
CREATE TABLE IF NOT EXISTS "JailDeclaration" (
    "cycleId" TEXT NOT NULL REFERENCES "Cycle"("id") ON DELETE CASCADE,
    "guildId" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    -- 1 à 40 (maximum d'un wipe).
    "years" INTEGER NOT NULL,
    -- Le membre lui-même, ou le staff qui corrige.
    "declaredById" TEXT NOT NULL,
    "declaredAt" DATETIME NOT NULL,
    PRIMARY KEY ("cycleId", "userId")
);
CREATE INDEX IF NOT EXISTS "JailDeclaration_guildId_userId_idx" ON "JailDeclaration"("guildId", "userId");
