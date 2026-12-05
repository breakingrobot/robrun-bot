import type { EncyclopediePage } from '@/api/types'
import { formatDay } from '@/lib/format'
import { BaremeDialog } from '@/pages/encyclopedie/BaremeDialog'
import { CalculatorsSection } from '@/pages/encyclopedie/CalculatorsSection'
import { FichesSection } from '@/pages/encyclopedie/FichesSection'
import { HeistsSection } from '@/pages/encyclopedie/HeistsSection'
import { ResaleSection } from '@/pages/encyclopedie/ResaleSection'

export type EncyclopedieViewProps = { guildId: string; page: EncyclopediePage }

export const EncyclopedieView = ({ guildId, page }: EncyclopedieViewProps) => {
  const { fiches, bareme, canEdit } = page
  return (
    <>
      <HeistsSection guildId={guildId} fiches={fiches} canEdit={canEdit} canLaunchOp={page.canLaunchOp} />
      <ResaleSection guildId={guildId} fiches={fiches} bareme={bareme} canEdit={canEdit} />
      <FichesSection guildId={guildId} kind="troc" fiches={fiches} canEdit={canEdit} />
      <FichesSection guildId={guildId} kind="cle" fiches={fiches} canEdit={canEdit} />
      <FichesSection guildId={guildId} kind="carte" fiches={fiches} canEdit={canEdit} />
      <CalculatorsSection
        bareme={bareme}
        actions={canEdit ? <BaremeDialog guildId={guildId} bareme={bareme} /> : undefined}
      />
      <p className="mt-6 text-xs text-ink-subtle">
        Barème vérifié le {formatDay(bareme.checkedOn)}
        {bareme.updatedBy ? ` par ${bareme.updatedBy.name}` : ' (relevé communautaire)'}. Le jeu change vite : chaque
        fiche porte sa date.
      </p>
    </>
  )
}
