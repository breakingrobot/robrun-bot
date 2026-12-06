import { describe, expect, it } from 'vitest'

import type { DistrictView } from '@/api/types'
import { checkDistrict, districtKey, findDistrict, readDistrict } from '@/lib/districts'

const rock: DistrictView = { id: 'd1', name: 'Fall Rock', tier: 2, label: 'Fall Rock T2' }

describe('readDistrict', () => {
  it('lit le niveau en fin de nom, comme l’autocomplétion le propose', () => {
    expect(readDistrict('  Fall   Rock t2 ')).toStrictEqual({ name: 'Fall Rock', tier: 2 })
    expect(readDistrict('Fall Rock')).toStrictEqual({ name: 'Fall Rock', tier: null })
    expect(readDistrict('T2')).toStrictEqual({ name: 'T2', tier: null })
    expect(readDistrict('Fall Rock T4')).toStrictEqual({ name: 'Fall Rock T4', tier: null })
  })

  it('retrouve un district sans tenir compte de la casse ni des espaces', () => {
    expect(districtKey(' Fall  ROCK ')).toBe('fall rock')
    expect(findDistrict('fall rock', [rock])).toBe(rock)
    expect(findDistrict('Iron Gate', [rock])).toBeUndefined()
  })
})

describe('checkDistrict', () => {
  it('ne redemande pas le niveau d’un district connu', () => {
    expect(checkDistrict({ district: 'fall rock', tier: '' }, [rock])).toStrictEqual({
      ok: true,
      value: { district: 'Fall Rock', tier: null },
    })
    expect(checkDistrict({ district: 'Fall Rock T2', tier: '' }, [rock])).toMatchObject({ ok: true })
  })

  it('signale un niveau différent de celui du référentiel', () => {
    expect(checkDistrict({ district: 'Fall Rock', tier: '3' }, [rock])).toStrictEqual({
      ok: false,
      error: 'Fall Rock est un district T2, pas T3 : laissez le niveau vide, ou demandez au staff de le corriger.',
    })
  })

  it('demande le niveau d’un district nouveau, dans le nom ou à part', () => {
    expect(checkDistrict({ district: 'Iron Gate', tier: '' }, [rock])).toStrictEqual({
      ok: false,
      error: '« Iron Gate » est un nouveau district : précisez son niveau (T1, T2 ou T3).',
    })
    expect(checkDistrict({ district: 'Iron Gate', tier: '1' }, [rock])).toStrictEqual({
      ok: true,
      value: { district: 'Iron Gate', tier: 1 },
    })
    expect(checkDistrict({ district: 'Iron Gate T1', tier: '' }, [])).toStrictEqual({
      ok: true,
      value: { district: 'Iron Gate', tier: 1 },
    })
    expect(checkDistrict({ district: 'Iron Gate T1', tier: '3' }, [])).toMatchObject({ ok: false })
  })

  it('liste pas encore chargée : le niveau n’est pas exigé, le serveur tranche', () => {
    expect(checkDistrict({ district: 'Fall Rock', tier: '' }, null)).toStrictEqual({
      ok: true,
      value: { district: 'Fall Rock', tier: null },
    })
    expect(checkDistrict({ district: 'Iron Gate T1', tier: '' }, null)).toStrictEqual({
      ok: true,
      value: { district: 'Iron Gate', tier: 1 },
    })
    expect(checkDistrict({ district: 'Iron Gate T1', tier: '3' }, null)).toMatchObject({ ok: false })
  })

  it('comme le bot : lettres, chiffres, espaces, tirets et apostrophes seulement', () => {
    expect(checkDistrict({ district: 'Saint-Ouen d’Été', tier: '1' }, [])).toMatchObject({ ok: true })
    expect(checkDistrict({ district: 'Fall *Rock*', tier: '1' }, [])).toStrictEqual({
      ok: false,
      error:
        'Le nom d’un district ne contient que des lettres, des chiffres, des espaces, des tirets et des apostrophes.',
    })
  })

  it('refuse un district vide, sauf en correction où il reste inchangé', () => {
    expect(checkDistrict({ district: '  ', tier: '' }, [rock])).toMatchObject({ ok: false })
    expect(checkDistrict({ district: '', tier: '' }, [rock], true)).toStrictEqual({
      ok: true,
      value: { district: '', tier: null },
    })
    expect(checkDistrict({ district: 'x'.repeat(41), tier: '1' }, [])).toMatchObject({ ok: false })
  })
})
