// Fiche demandée par l'adresse (`?cible=…`) absente de la galerie : lien ancien, autre serveur, ou archive au-delà
// des cibles montrées (l'export CSV les contient toutes).

import { Button } from '@/atoms/Button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/atoms/Dialog'

export type CibleMissingDialogProps = { onClose: () => void }

export const CibleMissingDialog = ({ onClose }: CibleMissingDialogProps) => (
  <Dialog open onOpenChange={(next) => !next && onClose()}>
    <DialogContent className="sm:max-w-md">
      <DialogHeader>
        <DialogTitle>Cible introuvable</DialogTitle>
        <DialogDescription>
          Cette cible n’existe pas (ou plus) sur ce serveur, ou elle sort de la galerie, qui en montre 200 au plus
          (ouvertes d’abord, puis les plus soutenues). L’export CSV (staff) les contient toutes.
        </DialogDescription>
      </DialogHeader>
      <DialogFooter>
        <Button variant="outline" onClick={onClose}>
          Retour à la galerie
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
)
