import { afterEach, expect, it, vi } from 'vitest'
import { commandListWorkLnks } from '@/lib/command'
import { fetchWorkLnks } from '@/lib/data/queries/workLnk'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

vi.mock('@/lib/command', () => ({ commandListWorkLnks: vi.fn() }))

afterEach(() => {
  queryClient.clear()
  vi.mocked(commandListWorkLnks).mockReset()
})

it('再確認時だけ空のキャッシュを更新し、確定した起動先は画面と共有する', async () => {
  const links: [number, string][] = [[2, 'sample.lnk']]
  const fetch = vi.mocked(commandListWorkLnks).mockResolvedValueOnce([]).mockResolvedValue(links)
  expect(await Promise.all([fetchWorkLnks('a'), fetchWorkLnks('a')])).toEqual([[], []])
  expect(fetch).toHaveBeenCalledTimes(1)

  expect(await fetchWorkLnks('a', true)).toEqual(links)
  expect(await fetchWorkLnks('a')).toEqual(links)
  expect(queryClient.getQueryData(queryKeys.workLnk.byId('a'))).toEqual(links)
  expect(fetch).toHaveBeenCalledTimes(2)
})
