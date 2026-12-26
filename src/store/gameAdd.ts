import type { GameStore } from '@/lib/command'
import { writable } from 'svelte/store'
import { localStorageWritable } from '@/lib/utils'

export const gameAdd = writable<{ setup?: boolean } | null>(null)
export interface InstallationRequest { workId: string, title: string, store: GameStore, storeId: string, url: string }
export const installationRequest = writable<InstallationRequest | null>(null)
export const waitingInstallations = localStorageWritable<(InstallationRequest & { requestedAt: number })[]>('waiting-installations', [])
export const showInstallations = writable(false)
export const deferredInstallations = localStorageWritable<Record<string, number>>('deferred-installations', {})
export function purchaseLibraryUrl(store: GameStore): string {
  switch (store) {
    case 'DMM': return 'https://dlsoft.dmm.co.jp/library/'
    case 'DLsite': return 'https://play.dlsite.com/library'
    default: {
      const exhaustive: never = store
      return exhaustive }
  }
}
