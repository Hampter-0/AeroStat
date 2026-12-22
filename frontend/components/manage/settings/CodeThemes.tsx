'use client'

import { useRef, useState, useTransition } from 'react'
import { deleteCodeTheme, importCodeTheme, saveCodeTheme, toggleCodeTheme } from '@/app/manage/(panel)/settings/actions'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import { useToast } from '@/components/manage/toast/Toasts'
import { Upload } from '@/components/icons'
import DataTable from '@/components/manage/DataTable'
import StateBadge from '@/components/StateBadge'
import CodeEditor from '@/components/manage/CodeEditor'
import type { CodeTheme } from '@/lib/code-themes'

const TARGETS = [
  { id: 'status', label: 'Status page' },
  { id: 'panel', label: 'Panel' },
  { id: 'both', label: 'Status page and panel' },
]

const EMPTY: CodeTheme = { id: 0, name: '', target: 'status', enabled: false, css: '', header_html: '', footer_html: '', js: '' }

function targetLabel(target: string): string {
  const found = TARGETS.find(function (item) {
    return item.id === target
  })
  if (found) {
    return found.label
  }
  return target
}

function parts(theme: CodeTheme): string[] {
  const list: string[] = []
  if (theme.css.trim()) {
    list.push('CSS')
  }
  if (theme.header_html.trim()) {
    list.push('Header')
  }
  if (theme.footer_html.trim()) {
    list.push('Footer')
  }
  if (theme.js.trim()) {
    list.push('JavaScript')
  }
  return list
}

function Editor({ theme, onDone, onDelete }: { theme: CodeTheme; onDone: (saved: CodeTheme | null) => void; onDelete: (theme: CodeTheme) => void }) {
  const show = useToast()
  const [draft, setDraft] = useState(theme)
  const [saving, startSaving] = useTransition()

  function setCode(name: 'css' | 'header_html' | 'footer_html' | 'js') {
    return function (next: string) {
      setDraft(function (current) {
        return { ...current, [name]: next }
      })
    }
  }

  function setField(name: keyof CodeTheme) {
    return function (event: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>) {
      setDraft({ ...draft, [name]: event.target.value })
    }
  }

  function save() {
    startSaving(async function () {
      const result = await saveCodeTheme(draft)
      if (result.error || !result.theme) {
        show(result.error || 'Could not save the theme', 'error')
        return
      }
      show('Saved', 'success')
      onDone(result.theme)
    })
  }

  function cancel() {
    onDone(null)
  }

  function remove() {
    onDelete(theme)
  }

  let heading = 'Create theme'
  if (theme.id) {
    heading = 'Edit ' + theme.name
  }
  let saveText = 'Save'
  if (saving) {
    saveText = 'Saving…'
  }

  return (
    <div className="manage-form code-theme-editor">
      <h2>{heading}</h2>
      <div className="code-theme-head">
        <label>
          <span>Name</span>
          <input value={draft.name} onChange={setField('name')} maxLength={80} placeholder="My theme" />
        </label>
        <label>
          <span>Applies to</span>
          <select value={draft.target} onChange={setField('target')}>
            {TARGETS.map(function (item) {
              return (
                <option value={item.id} key={item.id}>
                  {item.label}
                </option>
              )
            })}
          </select>
        </label>
      </div>
      <label>
        <span>CSS</span>
        <CodeEditor language="css" label="CSS" value={draft.css} onChange={setCode('css')} placeholder=".status-nav { background: #111; }" minHeight={220} />
        <small className="field-hint">Added to every page the theme applies to.</small>
      </label>
      <>
          <label>
            <span>Header HTML</span>
            <CodeEditor
              language="html"
              label="Header HTML"
              value={draft.header_html}
              onChange={setCode('header_html')}
              placeholder={'<div class="my-banner">We are moving to a new server on Friday.</div>'}
            />
            <small className="field-hint">Shown at the top of every status page, for a banner or announcement. The panel never shows it.</small>
          </label>
          <label>
            <span>Footer HTML</span>
            <CodeEditor
              language="html"
              label="Footer HTML"
              value={draft.footer_html}
              onChange={setCode('footer_html')}
              placeholder={'<p>© Example Ltd. <a href="/terms">Terms</a></p>'}
            />
            <small className="field-hint">Shown at the bottom of every status page. The panel never shows it.</small>
          </label>
          <label>
            <span>JavaScript</span>
            <CodeEditor language="javascript" label="JavaScript" value={draft.js} onChange={setCode('js')} placeholder={'console.log("Hello from the status page")'} />
            <small className="field-hint">Runs on every page the theme applies to once it has loaded, for analytics or a chat widget. Scripts in the HTML fields don’t run. Put them here.</small>
          </label>
      </>
      <div className="form-actions code-theme-editor-actions">
        {theme.id !== 0 && (
          <button type="button" className="button-danger" onClick={remove}>
            Delete
          </button>
        )}
        <span className="code-theme-editor-spacer" />
        <button type="button" className="button-secondary" onClick={cancel}>
          Cancel
        </button>
        <button type="button" className="button-primary" onClick={save} disabled={saving}>
          {saveText}
        </button>
      </div>
    </div>
  )
}

export default function CodeThemes({ themes: initial }: { themes: CodeTheme[] }) {
  const show = useToast()
  const confirm = useConfirm()
  const [themes, setThemes] = useState(initial)
  const [editing, setEditing] = useState<CodeTheme | null>(null)
  const [busy, startBusy] = useTransition()
  const fileRef = useRef<HTMLInputElement>(null)

  function create() {
    setEditing(EMPTY)
  }

  function done(saved: CodeTheme | null) {
    if (saved) {
      const exists = themes.some(function (theme) {
        return theme.id === saved.id
      })
      if (exists) {
        setThemes(
          themes.map(function (theme) {
            if (theme.id === saved.id) {
              return saved
            }
            return theme
          }),
        )
      } else {
        setThemes(themes.concat([saved]))
      }
    }
    setEditing(null)
  }

  async function remove(theme: CodeTheme) {
    const yes = await confirm({
      title: 'Delete "' + theme.name + '"?',
      message: 'The theme and its code are removed. Download it first if you want to keep it.',
      confirmText: 'Delete',
      danger: true,
    })
    if (!yes) {
      return
    }
    startBusy(async function () {
      const result = await deleteCodeTheme(theme.id)
      if (result.error) {
        show(result.error, 'error')
        return
      }
      setThemes(
        themes.filter(function (item) {
          return item.id !== theme.id
        }),
      )
      setEditing(null)
      show('Deleted', 'success')
    })
  }

  function chooseFile() {
    if (fileRef.current) {
      fileRef.current.click()
    }
  }

  function onFile(event: React.ChangeEvent<HTMLInputElement>) {
    const file = event.target.files && event.target.files[0]
    event.target.value = ''
    if (!file) {
      return
    }
    const formData = new FormData()
    formData.append('file', file)
    startBusy(async function () {
      const result = await importCodeTheme(formData)
      if (result.error || !result.theme) {
        show(result.error || 'Could not upload the theme', 'error')
        return
      }
      setThemes(themes.concat([result.theme]))
      show('Uploaded "' + result.theme.name + '". Turn it on when you are ready.', 'success')
    })
  }

  if (editing) {
    return <Editor key={editing.id} theme={editing} onDone={done} onDelete={remove} />
  }

  function rows(items: CodeTheme[]) {
    return items.map(function (theme) {
      function toggle(event: React.ChangeEvent<HTMLInputElement>) {
        const on = event.target.checked
        startBusy(async function () {
          const result = await toggleCodeTheme(theme.id, on)
          if (result.error) {
            show(result.error, 'error')
            return
          }
          setThemes(
            themes.map(function (item) {
              if (item.id === theme.id) {
                return { ...item, enabled: on }
              }
              return item
            }),
          )
          let message = '"' + theme.name + '" is off'
          if (on) {
            message = '"' + theme.name + '" is on'
          }
          show(message, 'success')
        })
      }
      function edit() {
        setEditing(theme)
      }
      function removeThis() {
        remove(theme)
      }
      let contains = <span className="table-muted">Empty</span>
      const list = parts(theme)
      if (list.length > 0) {
        contains = (
          <span className="code-theme-parts">
            {list.map(function (part) {
              return (
                <StateBadge tone="gray" key={part}>
                  {part}
                </StateBadge>
              )
            })}
          </span>
        )
      }
      return (
        <tr key={theme.id}>
          <td>
            <strong>{theme.name}</strong>
          </td>
          <td className="table-muted">{targetLabel(theme.target)}</td>
          <td>{contains}</td>
          <td>
            <label className="code-theme-toggle">
              <input type="checkbox" checked={theme.enabled} onChange={toggle} disabled={busy} aria-label={'Turn ' + theme.name + ' on or off'} />
            </label>
          </td>
          <td className="table-action">
            <span className="code-theme-row-actions">
              <a className="button-secondary" href={'/manage/settings/code/' + theme.id + '/download'}>
                Download
              </a>
              <button type="button" className="button-secondary" onClick={edit}>
                Edit
              </button>
              <button type="button" className="button-danger" onClick={removeThis} disabled={busy}>
                Delete
              </button>
            </span>
          </td>
        </tr>
      )
    })
  }

  function searchText(theme: CodeTheme): string {
    return theme.name + ' ' + targetLabel(theme.target)
  }

  const actions = (
    <>
      <input ref={fileRef} type="file" accept=".zip,application/zip" onChange={onFile} hidden />
      <button type="button" className="button-secondary button-with-icon" onClick={chooseFile} disabled={busy}>
        <Upload /> Upload zip
      </button>
      <button type="button" className="button-primary" onClick={create}>
        Create theme
      </button>
    </>
  )

  return (
    <DataTable
      items={themes}
      columns={[{ label: 'Name' }, { label: 'Applies to' }, { label: 'Contains' }, { label: 'Enabled' }, { label: 'Actions', hidden: true }]}
      rows={rows}
      searchText={searchText}
      noun="theme"
      nounPlural="themes"
      emptyText="No code themes yet. Create one, or upload a zip with style.css, header.html, footer.html, script.js and theme.json."
      actions={actions}
      className="code-themes-table"
    />
  )
}
