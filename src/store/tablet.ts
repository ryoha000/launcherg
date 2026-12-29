import type { LaunchHold } from '@/lib/command'
import { get, writable } from 'svelte/store'

type Choice = 'retry' | 'offline' | 'cancel'

export const showTablet = writable(false)
export const launchHold = writable<{ hold: LaunchHold, resolve: (value: Choice) => void } | null>(null)

export function resolveLaunchHold(hold: LaunchHold) {
  // A second launch cannot leave a stale offline confirmation on screen.
  get(launchHold)?.resolve('cancel')
  showTablet.set(false)
  return new Promise<Choice>((resolve) => {
    launchHold.set({
      hold,
      resolve: (choice) => {
        launchHold.set(null)
        resolve(choice)
      },
    })
  })
}
