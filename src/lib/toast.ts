import Toastify from 'toastify-js'

let undoToast: ReturnType<typeof Toastify> | undefined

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
