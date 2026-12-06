-- Districts nommés : en jeu, un emplacement se lit « Fall Rock T2 · colonie 12 » (district nommé avec son
-- niveau, numéro de colonie). Le numéro de terrain n'est pas visible en jeu : il n'est plus demandé.
--
-- Référentiel des districts d'un serveur Discord, alimenté au fil des déclarations et corrigé par le staff.
CREATE TABLE IF NOT EXISTS "District" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "guildId" TEXT NOT NULL,
    -- Nom tel qu'il s'affiche en jeu (« Fall Rock »).
    "name" TEXT NOT NULL,
    -- Clé de recherche : nom en minuscules, espaces réduits (« fall rock »).
    "nameKey" TEXT NOT NULL,
    -- Niveau fixe du district : 1 à 3 (T1 à T3).
    "tier" INTEGER NOT NULL CHECK ("tier" BETWEEN 1 AND 3),
    "createdById" TEXT NOT NULL,
    "createdAt" DATETIME NOT NULL,
    "updatedById" TEXT NOT NULL,
    "updatedAt" DATETIME NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS "District_guildId_nameKey_idx" ON "District"("guildId", "nameKey");

-- Bases d'équipe et cibles pointent vers leur district. Les anciennes colonnes restent (SQLite) : "district"
-- (numéro) vaut 0 et "plot" est vide sur les lignes nouvelles ; une ligne ancienne, sans "districtId", se lit
-- encore « District 3 · colonie 12 ». Un district encore utilisé n'est pas supprimé (fusion à la place).
ALTER TABLE "RaidBase" ADD COLUMN "districtId" TEXT REFERENCES "District"("id") ON DELETE SET NULL;
ALTER TABLE "Cible" ADD COLUMN "districtId" TEXT REFERENCES "District"("id") ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS "RaidBase_districtId_idx" ON "RaidBase"("districtId");
CREATE INDEX IF NOT EXISTS "Cible_districtId_idx" ON "Cible"("districtId");
