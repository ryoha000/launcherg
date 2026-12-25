// string キー専用の KV キャッシュ
export function createKvCache<V>(namespace: string) {
  const prefix = `launcherg:${namespace}:`
  // Chrome とのやり取りをまとめつつ、大きなライブラリでも一度に全件を複製しない。
  const readBatchSize = 1000
  async function getMany(keys: readonly string[]) {
    const result = new Map<string, V>()
    for (let start = 0; start < keys.length; start += readBatchSize) {
      const batch = keys.slice(start, start + readBatchSize)
      const records = await new Promise<Record<string, unknown>>((resolve) => {
        chrome.storage.local.get(batch.map(key => prefix + key), items => resolve(items ?? {}))
      })
      for (const key of batch) {
        const value = records[prefix + key]
        if (value !== undefined)
          result.set(key, value as V)
      }
    }
    return result
  }

  async function setMany(entries: ReadonlyMap<string, V>) {
    if (!entries.size)
      return
    const data: Record<string, V> = {}
    for (const [key, value] of entries)
      data[prefix + key] = value
    await new Promise<void>((resolve) => {
      chrome.storage.local.set(data, resolve)
    })
  }

  return {
    getMany,
    setMany,
    async get(key: string): Promise<V | null> {
      return (await getMany([key])).get(key) ?? null
    },
    set(key: string, value: V) {
      return setMany(new Map([[key, value]]))
    },
  }
}

export type KvCache<V> = ReturnType<typeof createKvCache<V>>
