import { invoke } from '@tauri-apps/api/core'
import { afterEach, expect, it, vi } from 'vitest'
import { fetchHostLogMessage, fetchHostLogPage } from '@/lib/data/queries/hostLogs'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

afterEach(() => {
  queryClient.clear()
  vi.mocked(invoke).mockReset()
})

it('連携ログは一覧でプレビューだけ取得し、更新時に最新のページを受け取る', async () => {
  const page = { limit: 50, offset: 100, typ: 1, level: 3 }
  const api = vi.mocked(invoke).mockResolvedValue({ items: [], total: 100 })

  await Promise.all([fetchHostLogPage(page), fetchHostLogPage({ ...page })])
  expect(api).toHaveBeenCalledOnce()
  expect(api).toHaveBeenCalledWith('get_native_host_logs', { request: { ...page, preview: true } })

  api.mockResolvedValueOnce({ items: [], total: 102 })
  expect((await fetchHostLogPage(page)).total).toBe(102)
  expect(api).toHaveBeenCalledTimes(2)
})

it('連携ログの全文はIDで取得し表示に渡した後は破棄する', async () => {
  const full = '作品'.repeat(50_000)
  const api = vi.mocked(invoke).mockResolvedValue(full)
  const result = await fetchHostLogMessage(123)

  expect(result).toBe(full)
  expect(api).toHaveBeenCalledWith('get_native_host_log_message', { logId: 123 })
  await vi.waitFor(() => expect(queryClient.getQueryState(queryKeys.hostLogs.message(123))).toBeUndefined())
})
