import type { InstallationJob } from '@/lib/command'
import Toastify from 'toastify-js'

let undoToast: ReturnType<typeof Toastify> | undefined
const installationToasts = new Map<string, ReturnType<typeof Toastify>>()

// 開始待ちの時点ではジョブIDがないので、ストアと作品IDで前の通知を差し替える。
export function updateInstallationToast(item: Pick<InstallationJob, 'store' | 'storeId'>, text?: string, error = false) {
  const key = `${item.store}:${item.storeId}`
  installationToasts.get(key)?.hideToast()
  installationToasts.delete(key)
  if (!text)
    return
  const toast = Toastify({
    text,
    duration: error ? 5000 : 3000,
    gravity: 'bottom',
    position: 'right',
    className: 'text-body2',
    style: {
      'background': error ? '#3d2d30' : '#22272e',
      'border': error ? '1px solid #85534e' : '1px solid #444c56',
      'color': error ? '#ffaaa4' : '#cdd9e5',
      'border-radius': '0.5rem',
      'overflow-wrap': 'anywhere',
    },
    callback: () => {
      if (installationToasts.get(key) === toast)
        installationToasts.delete(key)
    },
  })
  installationToasts.set(key, toast)
  toast.showToast()
}

export function showUndoToast(message: string, undo: () => void) {
  undoToast?.hideToast()
  const node = document.createElement('div')
  node.className = 'flex items-center gap-4 text-body2'
  const button = document.createElement('button')
  button.className = 'whitespace-nowrap bg-transparent text-text-white underline font-bold'
  button.textContent = '元に戻す'
  node.append(message, button)
  const toast = Toastify({
    node,
    duration: 8000,
    gravity: 'bottom',
    position: 'right',
    stopOnFocus: true,
    style: { border: '1px solid #444c56' },
    callback: () => {
      if (undoToast === toast)
        undoToast = undefined
    },
  })
  button.onclick = () => {
    button.disabled = true
    toast.hideToast()
    undo()
  }
  undoToast = toast
  toast.showToast()
}

export function showInfoToast(text: string, duration = 3000) {
  Toastify({
    text,
    duration,
    gravity: 'bottom', // `top` or `bottom`
    position: 'right', // `left`, `center` or `right`
    stopOnFocus: true, // Prevents dismissing of toast on hover
    style: {
      'background': '#22272e',
      'border': '1px solid #444c56',
      'border-radius': '0.5rem',
    },
  }).showToast()
}

export function showErrorToast(text: string, duration = 5000) {
  Toastify({
    text,
    duration,
    gravity: 'bottom', // `top` or `bottom`
    position: 'right', // `left`, `center` or `right`
    stopOnFocus: true, // Prevents dismissing of toast on hover
    style: {
      'background': '#EA4E60',
      'border': '1px solid #EA4E60',
      'color': '#FFFFFF',
      'border-radius': '0.5rem',
    },
  }).showToast()
}
