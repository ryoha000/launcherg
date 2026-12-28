import { fetch } from '@tauri-apps/plugin-http'
import { EROGAMESCAPE_BASE_URL } from '@/lib/erogamescape'
import { convertSpecialCharacters } from '@/lib/utils'

export async function scrapeSql(query: string, colNums: number, strict = false) {
  try {
    const formData = new FormData()
    formData.append('sql', query)
    const response = await fetch(
      `${EROGAMESCAPE_BASE_URL}/sql_for_erogamer_form.php`,
      {
        method: 'POST',
        body: formData,
      },
    )
    if (strict && !response.ok)
      throw new Error('批評空間に接続できませんでした。')
    const parser = new DOMParser()
    const doc = parser.parseFromString(await response.text(), 'text/html')

    const result = doc.querySelector('#query_result_main')
    if (strict && (!result || (!result.querySelector('table') && result.textContent?.trim())))
      throw new Error('批評空間からデータを取得できませんでした。')
    const rows: string[][] = []
    doc.querySelectorAll('#query_result_main tr').forEach((tr, i) => {
      if (i === 0) {
        return
      }
      const row: string[] = []
      const cells = tr.children
      for (let index = 0; index < colNums; index++) {
        const col = cells[index]
        if (!col || col.tagName !== 'TD')
          return
        // テキストだけのセルは DOMParser が既に実体参照を展開済み。
        row.push(!strict && col.childElementCount ? convertSpecialCharacters(col.innerHTML) : col.textContent ?? '')
      }
      rows.push(row)
    })
    return rows
  }
  catch (e) {
    if (strict)
      throw e
    console.error(e)
    return []
  }
}
