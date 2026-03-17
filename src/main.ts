import './style.css'
import { invoke } from './tauri'

type ClipboardEntry = {
  id: number
  content: string
  created_at: string
  is_pinned: number
}

type AppStatus = {
  organizer_enabled: boolean
  clipboard_enabled: boolean
}

const appEl = document.querySelector<HTMLDivElement>('#app')!

appEl.innerHTML = `
  <header class="header">
    <div>
      <h1>Clipboard History</h1>
      <div class="sub" id="status">Loading…</div>
    </div>
    <div class="actions">
      <button id="refresh" type="button">Refresh</button>
    </div>
  </header>
  <main>
    <div id="error" class="error" hidden></div>
    <div id="list" class="list"></div>
  </main>
`

const statusEl = document.querySelector<HTMLDivElement>('#status')!
const listEl = document.querySelector<HTMLDivElement>('#list')!
const errorEl = document.querySelector<HTMLDivElement>('#error')!
const refreshBtn = document.querySelector<HTMLButtonElement>('#refresh')!

function setError(message: string | null) {
  if (!message) {
    errorEl.hidden = true
    errorEl.textContent = ''
    return
  }
  errorEl.hidden = false
  errorEl.textContent = message
}

async function loadStatus() {
  const status = await invoke<AppStatus>('get_status')
  const organizer = status.organizer_enabled ? 'Organizer: ON' : 'Organizer: PAUSED'
  const clipboard = status.clipboard_enabled ? 'Clipboard: ON' : 'Clipboard: PAUSED'
  statusEl.textContent = `${organizer} · ${clipboard}`
}

function preview(text: string) {
  const flat = text.replace(/\r\n/g, '\n').replace(/\n/g, ' ')
  return flat.length > 240 ? `${flat.slice(0, 240)}…` : flat
}

async function copy(content: string) {
  await invoke<void>('copy_to_clipboard', { content })
}

async function refresh() {
  try {
    setError(null)
    await loadStatus()
    const entries = await invoke<ClipboardEntry[]>('get_clipboard_history', { limit: 50 })

    listEl.innerHTML = ''
    for (const entry of entries) {
      const row = document.createElement('div')
      row.className = 'row'

      const meta = document.createElement('div')
      meta.className = 'meta'
      meta.textContent = entry.created_at || ''

      const content = document.createElement('div')
      content.className = 'content'
      content.textContent = preview(entry.content || '')
      content.title = entry.content || ''

      const btn = document.createElement('button')
      btn.className = 'copy'
      btn.type = 'button'
      btn.textContent = 'Copy'
      btn.addEventListener('click', async () => {
        try {
          await copy(entry.content || '')
        } catch (e) {
          setError(String(e))
        }
      })

      row.appendChild(meta)
      row.appendChild(content)
      row.appendChild(btn)
      listEl.appendChild(row)
    }
  } catch (e) {
    setError(String(e))
  }
}

refreshBtn.addEventListener('click', refresh)
window.addEventListener('focus', refresh)
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) void refresh()
})
refresh()
