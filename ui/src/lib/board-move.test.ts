import { describe, expect, it } from 'vitest'

import { moveActions, moveRefusal } from '@/lib/board-move'

const user = '42'
/** Seule l'équipe `b` a son trio complet. */
const full = (teamId: string) => teamId === 'b'

describe('glisser-déposer des équipes (staff)', () => {
  it('de la réserve vers une équipe : inscription à la place visée', () => {
    expect(
      moveActions({ userId: user, from: { kind: 'reserve' } }, { kind: 'team', teamId: 'a', role: 'titulaire' }),
    ).toStrictEqual([{ kind: 'join', teamId: 'a', body: { role: 'titulaire', userId: user } }])
  })

  it('dans la même équipe : changement de place, rien si la place est la même', () => {
    const from = { kind: 'team', teamId: 'a', role: 'titulaire' } as const
    expect(moveActions({ userId: user, from }, { kind: 'team', teamId: 'a', role: 'remplacant' })).toStrictEqual([
      { kind: 'join', teamId: 'a', body: { role: 'remplacant', userId: user } },
    ])
    expect(moveActions({ userId: user, from }, from)).toStrictEqual([])
    expect(moveActions({ userId: user, from: { kind: 'reserve' } }, { kind: 'reserve' })).toStrictEqual([])
  })

  it('titulaire vers le trio d’une autre équipe : il quitte la sienne d’abord (un seul trio par cycle)', () => {
    expect(
      moveActions(
        { userId: user, from: { kind: 'team', teamId: 'a', role: 'titulaire' } },
        { kind: 'team', teamId: 'b', role: 'titulaire' },
      ),
    ).toStrictEqual([
      { kind: 'leave', teamId: 'a', userId: user },
      { kind: 'join', teamId: 'b', body: { role: 'titulaire', userId: user } },
    ])
  })

  it('remplaçant vers une autre équipe : inscrit d’abord, puis retiré de l’ancienne', () => {
    expect(
      moveActions(
        { userId: user, from: { kind: 'team', teamId: 'a', role: 'remplacant' } },
        { kind: 'team', teamId: 'b', role: 'titulaire' },
      ),
    ).toStrictEqual([
      { kind: 'join', teamId: 'b', body: { role: 'titulaire', userId: user } },
      { kind: 'leave', teamId: 'a', userId: user },
    ])
  })

  it('vers la réserve : un titulaire quitte son équipe avant (la réserve refuse les titulaires)', () => {
    expect(
      moveActions({ userId: user, from: { kind: 'team', teamId: 'a', role: 'titulaire' } }, { kind: 'reserve' }),
    ).toStrictEqual([
      { kind: 'leave', teamId: 'a', userId: user },
      { kind: 'reserve-join', userId: user },
    ])
    expect(
      moveActions({ userId: user, from: { kind: 'team', teamId: 'a', role: 'remplacant' } }, { kind: 'reserve' }),
    ).toStrictEqual([
      { kind: 'reserve-join', userId: user },
      { kind: 'leave', teamId: 'a', userId: user },
    ])
  })

  it('de la réserve vers les remplaçants : inscrit, et toujours dans la réserve (règle du bot)', () => {
    expect(
      moveActions({ userId: user, from: { kind: 'reserve' } }, { kind: 'team', teamId: 'a', role: 'remplacant' }),
    ).toStrictEqual([{ kind: 'join', teamId: 'a', body: { role: 'remplacant', userId: user } }])
  })

  it('trio complet : refusé avant toute requête (sinon le titulaire perdrait sa place)', () => {
    const toB = { kind: 'team', teamId: 'b', role: 'titulaire' } as const
    expect(moveRefusal({ userId: user, from: { kind: 'team', teamId: 'a', role: 'titulaire' } }, toB, full)).toBe(
      'Le trio de cette équipe est complet.',
    )
    expect(
      moveRefusal({ userId: user, from: { kind: 'team', teamId: 'b', role: 'remplacant' } }, toB, full),
    ).not.toBeNull()
    expect(moveRefusal({ userId: user, from: { kind: 'reserve' } }, toB, full)).not.toBeNull()
  })

  it('trio complet : les remplaçants et un trio incomplet restent ouverts', () => {
    const from = { kind: 'team', teamId: 'a', role: 'titulaire' } as const
    expect(moveRefusal({ userId: user, from }, { kind: 'team', teamId: 'b', role: 'remplacant' }, full)).toBeNull()
    expect(moveRefusal({ userId: user, from }, { kind: 'team', teamId: 'c', role: 'titulaire' }, full)).toBeNull()
    expect(moveRefusal({ userId: user, from }, { kind: 'reserve' }, full)).toBeNull()
  })
})
