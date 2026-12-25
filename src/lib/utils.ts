import { writable } from 'svelte/store'

export function createWritable<T>(initialValue: T) {
  let _value = initialValue
  const store = writable<T>(initialValue)
  store.subscribe((v) => {
    _value = v
  })
  return [store, () => _value] as const
}

export function localStorageWritable<T>(key: string, initialValue: T) {
  const stored = localStorage.getItem(key)
  const store = writable<T>(stored ? JSON.parse(stored) : initialValue)
  store.subscribe(value => localStorage.setItem(key, JSON.stringify(value)))
  return store
}

export function createLocalStorageWritable<T>(key: string, initialValue: T) {
  let _value = initialValue
  const store = localStorageWritable<T>(key, initialValue)
  store.subscribe((v) => {
    _value = v
  })
  return [store, () => _value] as const
}

export type Cache<S extends string | number, U> = Record<
  S,
  { createdAt: number, value: U }
>

export function createLocalStorageCache<K extends string | number, T>(key: string, fetcher: (key: K) => Promise<T>, invalidateMilliseconds = 1000 * 60 * 60 * 24) {
  let cache: Cache<K, T> | undefined
  const pending = new Map<K, Promise<T>>()

  return async (id: K) => {
    // 詳細画面を開くまで、大きな作品情報や攻略一覧の読み込みを行わない。
    if (!cache) {
      const stored = localStorage.getItem(key)
      cache = stored ? JSON.parse(stored) as Cache<K, T> : {} as Cache<K, T>
    }
    const now = Date.now()
    const cached = cache[id]
    if (cached && now < cached.createdAt + invalidateMilliseconds)
      return cached.value

    const inFlight = pending.get(id)
    if (inFlight)
      return inFlight
    const request = fetcher(id)
    pending.set(id, request)
    try {
      const value = await request
      cache[id] = { value, createdAt: now }
      localStorage.setItem(key, JSON.stringify(cache))
      return value
    }
    finally {
      pending.delete(id)
    }
  }
}

export function convertSpecialCharacters(str: string) {
  const tempElement = document.createElement('textarea')
  tempElement.innerHTML = str
  const val = tempElement.value
  tempElement.remove()
  return val
}

export function isNotNullOrUndefined<T>(src: T | null | undefined): src is T {
  return src !== null && src !== undefined
}

export const rand = (max = 100000) => Math.floor(Math.random() * max)
