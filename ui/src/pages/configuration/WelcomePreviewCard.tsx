// Aperçu des messages de l'accueil, à la manière de Discord : bienvenue (embed) et départ.

import { ImageOff } from 'lucide-react'

import type { WelcomePreview } from '@/lib/reglages-accueil'

export type WelcomePreviewCardProps = { preview: WelcomePreview; avatarUrl: string | null }

export const WelcomePreviewCard = ({ preview, avatarUrl }: WelcomePreviewCardProps) => (
  <div className="grid gap-4">
    <div>
      <p className="mb-1.5 text-xs text-ink-subtle">
        {preview.channel
          ? `Dans ${preview.channel}, à chaque arrivée`
          : 'Aucun salon de bienvenue : rien n’est envoyé.'}
      </p>
      <article
        aria-label="Aperçu du message de bienvenue"
        className="rounded-md border-l-4 border-[#57f287] bg-muted p-3 text-sm text-ink"
      >
        <div className="flex gap-3">
          <div className="min-w-0 flex-1">
            <h3 className="font-semibold break-words">{preview.title}</h3>
            <p className="mt-1 break-words">{preview.greeting}</p>
            <p className="mt-2 break-words whitespace-pre-line">{preview.text}</p>
            {preview.rank && <p className="mt-2 font-medium">{preview.rank}</p>}
          </div>
          {avatarUrl && <img src={avatarUrl} alt="" className="size-12 shrink-0 rounded-full" />}
        </div>
        {preview.links.length > 0 && (
          <dl className="mt-3 flex flex-wrap gap-x-6 gap-y-2">
            {preview.links.map((link) => (
              <div key={link.label}>
                <dt className="text-xs font-semibold">{link.label}</dt>
                <dd className="text-staff">{link.channel}</dd>
              </div>
            ))}
          </dl>
        )}
        {preview.image &&
          (preview.image.shown ? (
            <img src={preview.image.url} alt="Bannière du message" className="mt-3 max-h-48 rounded-md object-cover" />
          ) : (
            <p className="mt-3 flex items-center gap-2 rounded-md border border-dashed p-2 text-xs text-ink-muted">
              <ImageOff className="size-4 shrink-0" aria-hidden />
              Image hors de Discord : envoyée avec le message, non affichée ici.
            </p>
          ))}
        <p className="mt-3 text-xs text-ink-subtle">{preview.footer} · date et heure de l’arrivée</p>
      </article>
    </div>
    <div>
      <p className="mb-1.5 text-xs text-ink-subtle">
        {preview.goodbye ? `Dans ${preview.goodbye.channel}, à chaque départ` : 'Aucun message de départ.'}
      </p>
      {preview.goodbye && (
        <p aria-label="Aperçu du message de départ" className="rounded-md bg-muted p-3 text-sm break-words text-ink">
          {preview.goodbye.text}
        </p>
      )}
    </div>
  </div>
)
