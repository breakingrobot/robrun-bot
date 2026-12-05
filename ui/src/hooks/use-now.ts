// Heure courante, relue à intervalle régulier : comptes à rebours et durées « depuis… ».

import { useEffect, useState } from 'react'

export const useNow = (intervalMs = 30_000) => {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = globalThis.setInterval(() => setNow(Date.now()), intervalMs)
    return () => globalThis.clearInterval(timer)
  }, [intervalMs])
  return now
}
