import { createMutation } from '@tanstack/svelte-query'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'

export function useCopyTextMutation() {
  return createMutation({ mutationFn: writeText })
}
