<script lang='ts'>
  import type EasyMDE from 'easymde'
  import { convertFileSrc } from '@tauri-apps/api/core'
  import { readImage } from '@tauri-apps/plugin-clipboard-manager'
  import { open } from '@tauri-apps/plugin-dialog'
  import {
    commandSaveScreenshotByPid,
    commandUploadImage,
  } from '@/lib/command'
  import { showErrorToast } from '@/lib/toast'
  import { startProcessMap } from '@/store/startProcessMap'

  const { route }: { route?: { result: { path: { params: { id?: string } } } } } = $props()
  const id = $derived(route?.result?.path?.params?.id ?? '')

  const editor = Promise.all([import('easymde'), import('easymde/dist/easymde.min.css')])

  const mde = (node: HTMLTextAreaElement, Editor: typeof EasyMDE) => {
    const insertImage = (easyMDE: EasyMDE, imagePath: string) => {
      const cm = easyMDE.codemirror
      const { line } = cm.getCursor()
      cm.replaceRange(`\n![](${imagePath})\n`, { line, ch: cm.getLine(line).length })
      cm.setCursor({ line: line + 2, ch: 0 })
    }
    const easyMDE = new Editor({
      element: node,
      spellChecker: false,
      sideBySideFullscreen: false,
      previewImagesInEditor: true,
      autofocus: true,
      autosave: {
        enabled: true,
        delay: 1000,
        uniqueId: `memo-${id}`,
      },
      toolbar: [
        'bold',
        'italic',
        'heading',
        '|',
        'quote',
        'unordered-list',
        'ordered-list',
        '|',
        'link',
        {
          name: 'image',
          action: async () => {
            const selected = await open({
              multiple: false,
              filters: [
                {
                  name: 'Image',
                  extensions: ['png', 'jpeg', 'jpg', '*'],
                },
              ],
            })
            if (selected === null || Array.isArray(selected)) {
              return
            }
            insertImage(easyMDE, selected)
          },
          className: 'fa fa-picture-o',
          title: 'Insert image',
        },
        {
          name: 'screenshot',
          action: async () => {
            const startProcessId = $startProcessMap[id]
            try {
              const screenshotPath = await commandSaveScreenshotByPid(
                id,
                startProcessId,
              )
              insertImage(easyMDE, screenshotPath)
            }
            catch (e) {
              showErrorToast('スクリーンショットの取得に失敗しました')
              console.error(e)
            }
          },
          className: 'fa fa-desktop',
          title: 'Insert screenshot',
        },
      ],
      imagesPreviewHandler: imagePath => convertFileSrc(imagePath),
    })
    const clipboardPng = async (event: ClipboardEvent) => {
      // ブラウザが貼り付け時に提供するPNGはそのまま使う。
      const png = Array.from(event.clipboardData?.files ?? []).find(file => file.type === 'image/png')
      if (png)
        return png.arrayBuffer()
      if (event.clipboardData?.types.includes('text/plain'))
        return undefined

      // WebView からファイルが渡されない場合だけネイティブのクリップボードを使う。
      const image = await readImage()
      try {
        const [rgba, size] = await Promise.all([image.rgba(), image.size()])
        const canvas = document.createElement('canvas')
        canvas.width = size.width
        canvas.height = size.height
        const ctx = canvas.getContext('2d')
        if (!ctx)
          return undefined
        const pixels = new Uint8ClampedArray(rgba.buffer as ArrayBuffer, rgba.byteOffset, rgba.byteLength)
        ctx.putImageData(new ImageData(pixels, size.width, size.height), 0, 0)
        const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/png'))
        return blob?.arrayBuffer()
      }
      finally {
        await image.close()
      }
    }
    const onPaste = async (event: ClipboardEvent) => {
      const workId = id
      try {
        const png = await clipboardPng(event)
        if (png && node.isConnected) {
          const path = await commandUploadImage(workId, png)
          if (node.isConnected)
            insertImage(easyMDE, path)
        }
      }
      catch {}
    }
    const ele = easyMDE.codemirror.getWrapperElement().closest<HTMLElement>('.EasyMDEContainer')
    ele?.addEventListener('paste', onPaste)

    return {
      destroy: () => {
        ele?.removeEventListener('paste', onPaste)
        easyMDE.cleanup()
        easyMDE.toTextArea()
      },
    }
  }
</script>

<div class='h-full min-w-0 w-full'>
  {#await editor then [module]}
    {#key id}
      <textarea id='mde' use:mde={module.default}></textarea>
    {/key}
  {:catch}
    <p role='alert'>メモのエディターを読み込めませんでした。</p>
  {/await}
</div>
