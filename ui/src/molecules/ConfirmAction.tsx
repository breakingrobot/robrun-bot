import type { ReactNode } from 'react'

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/atoms/AlertDialog'

export type ConfirmActionProps = {
  /** Bouton qui ouvre la confirmation. */
  trigger: ReactNode
  title: ReactNode
  description: ReactNode
  confirm: string
  pending?: boolean
  onConfirm: () => void
}

/** Action irréversible confirmée dans un dialogue (« Clore le cycle ? »). */
export const ConfirmAction = ({
  trigger,
  title,
  description,
  confirm,
  pending = false,
  onConfirm,
}: ConfirmActionProps) => (
  <AlertDialog>
    <AlertDialogTrigger asChild>{trigger}</AlertDialogTrigger>
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>{title}</AlertDialogTitle>
        <AlertDialogDescription>{description}</AlertDialogDescription>
      </AlertDialogHeader>
      <AlertDialogFooter>
        <AlertDialogCancel>Annuler</AlertDialogCancel>
        <AlertDialogAction disabled={pending} onClick={onConfirm}>
          {confirm}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  </AlertDialog>
)
