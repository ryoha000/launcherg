import { createReadingConverter } from './readings'

// 作品オブジェクトやファイルパスは受け取らず、重複を除いた読みだけを変換する。
globalThis.onmessage = (event: MessageEvent<string[]>) => {
  globalThis.postMessage(event.data.map(createReadingConverter()))
}
