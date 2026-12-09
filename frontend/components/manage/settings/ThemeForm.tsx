'use client'

import { useEffect, useState } from 'react'
import { Check } from '@/components/icons'
import ColorPicker from '@/components/manage/settings/ColorPicker'
import SettingsForm from '@/components/manage/settings/SettingsForm'
import { applyTheme, readChoice } from '@/lib/theme-client'
import { useUnsavedGuard } from '@/lib/use-unsaved-guard'
import { COLOR_TOKENS, DEFAULT_THEME, THEMES, allOverrides, findTheme, previewCss, type Theme, type ThemeMode } from '@/lib/theme-colors'

const HEX = /^#[0-9a-fA-F]{6}$/

type Colors = Record<ThemeMode, Record<string, string>>
type AllColors = Record<string, Colors>

function startValues(saved: unknown, themeId: string, accent: string): AllColors {
  const values: AllColors = {}
  for (const [id, colors] of Object.entries(allOverrides(saved, themeId))) {
    values[id] = { light: { ...(colors.light || {}) }, dark: { ...(colors.dark || {}) } }
  }
  if (HEX.test(accent)) {
    const current = values[DEFAULT_THEME] || { light: {}, dark: {} }
    const base = findTheme(DEFAULT_THEME)
    for (const mode of ['light', 'dark'] as ThemeMode[]) {
      if (!current[mode].accent && accent.toLowerCase() !== base[mode].accent) {
        current[mode].accent = accent.toLowerCase()
      }
    }
    values[DEFAULT_THEME] = current
  }
  return values
}

function cleanColors(colors: Colors): Colors {
  const clean: Colors = { light: {}, dark: {} }
  for (const which of ['light', 'dark'] as ThemeMode[]) {
    for (const [id, value] of Object.entries(colors[which])) {
      if (HEX.test(value)) {
        clean[which][id] = value.toLowerCase()
      }
    }
  }
  return clean
}

function countChanges(colors: Record<ThemeMode, Record<string, string>>): number {
  return Object.keys(colors.light).length + Object.keys(colors.dark).length
}

function savedJson(all: AllColors): string {
  const saved: AllColors = {}
  for (const [id, themeColors] of Object.entries(all)) {
    const clean = cleanColors(themeColors)
    if (countChanges(clean) > 0) {
      saved[id] = clean
    }
  }
  return JSON.stringify(saved)
}

function MiniPage({ colors }: { colors: Record<string, string> }) {
  return (
    <span className="theme-mini" style={{ background: colors.background }}>
      <span className="theme-mini-card" style={{ background: colors.surface, borderColor: colors.border }}>
        <span className="theme-mini-title" style={{ background: colors.text }} />
        <span className="theme-mini-accent" style={{ background: colors.accent }} />
        <span className="theme-mini-line" style={{ background: colors.muted }} />
        <span className="theme-mini-dots">
          <span style={{ background: colors.operational }} />
          <span style={{ background: colors.degraded }} />
          <span style={{ background: colors.major }} />
          <span style={{ background: colors.down }} />
          <span style={{ background: colors.maintenance }} />
        </span>
      </span>
    </span>
  )
}

function ThemeCard({ theme, active, onPick }: { theme: Theme; active: boolean; onPick: (id: string) => void }) {
  function pick() {
    onPick(theme.id)
  }

  let className = 'theme-card'
  if (active) {
    className = 'theme-card active'
  }

  return (
    <label className={className}>
      <input type="radio" name="theme-choice" value={theme.id} checked={active} onChange={pick} />
      <span className="theme-card-preview">
        <MiniPage colors={theme.light} />
        <MiniPage colors={theme.dark} />
      </span>
      <span className="theme-card-name">
        {theme.name}
        {active && <Check size={14} aria-label="In use" />}
      </span>
    </label>
  )
}

export default function ThemeForm({ savedTheme, savedColors, savedAccent }: { savedTheme: string; savedColors: unknown; savedAccent: string }) {
  const startTheme = findTheme(savedTheme).id
  const [themeId, setThemeId] = useState(startTheme)
  const [mode, setMode] = useState<ThemeMode>('light')
  const [all, setAll] = useState(function () {
    return startValues(savedColors, startTheme, savedAccent)
  })
  const [saved, setSaved] = useState(function () {
    return { themeId: startTheme, all: startValues(savedColors, startTheme, savedAccent) }
  })
  const [open, setOpen] = useState(false)
  const theme = findTheme(themeId)
  const colors: Colors = all[themeId] || { light: {}, dark: {} }

  const hidden = savedJson(all)
  const dirty = themeId !== saved.themeId || hidden !== savedJson(saved.all)

  useUnsavedGuard(dirty)

  useEffect(function () {
    return function () {
      applyTheme(readChoice())
    }
  }, [])

  useEffect(
    function () {
      const saved = document.getElementById('theme-colors')
      if (saved instanceof HTMLStyleElement) {
        saved.disabled = dirty
      }
      return function () {
        if (saved instanceof HTMLStyleElement) {
          saved.disabled = false
        }
      }
    },
    [dirty],
  )

  function setColor(id: string, value: string) {
    const next = { light: { ...colors.light }, dark: { ...colors.dark } }
    if (value === '') {
      delete next[mode][id]
    } else {
      next[mode][id] = value
    }
    setAll({ ...all, [themeId]: next })
  }

  function resetAll() {
    setAll({ ...all, [themeId]: { light: {}, dark: {} } })
  }

  function undoChanges() {
    setThemeId(saved.themeId)
    setAll(saved.all)
  }

  function onSaved(sent: FormData) {
    const sentTheme = findTheme(String(sent.get('theme') || '')).id
    let sentAll: AllColors = {}
    const sentColors = String(sent.get('theme_colors') || '')
    if (sentColors !== '') {
      sentAll = JSON.parse(sentColors)
    }
    setSaved({ themeId: sentTheme, all: sentAll })
  }

  function showMode(next: ThemeMode) {
    setMode(next)
    document.documentElement.dataset.theme = next
  }

  function showLight() {
    showMode('light')
  }

  function showDark() {
    showMode('dark')
  }

  function toggle() {
    if (!open) {
      let current: ThemeMode = 'light'
      if (document.documentElement.dataset.theme === 'dark') {
        current = 'dark'
      }
      showMode(current)
    }
    setOpen(!open)
  }

  const clean = cleanColors(colors)

  let lightLabel = 'Light'
  if (Object.keys(clean.light).length > 0) {
    lightLabel = 'Light (' + Object.keys(clean.light).length + ')'
  }
  let darkLabel = 'Dark'
  if (Object.keys(clean.dark).length > 0) {
    darkLabel = 'Dark (' + Object.keys(clean.dark).length + ')'
  }

  let lightClass = ''
  let darkClass = ''
  if (mode === 'light') {
    lightClass = 'active'
  } else {
    darkClass = 'active'
  }

  let toggleText = 'Customize colours'
  const changes = countChanges(clean)
  if (changes === 1) {
    toggleText = 'Customize colours (1 change)'
  } else if (changes > 1) {
    toggleText = 'Customize colours (' + changes + ' changes)'
  }

  return (
    <SettingsForm hideSave={dirty} onSaved={onSaved}>
      {dirty && <style>{previewCss(themeId, colors)}</style>}
      <input type="hidden" name="theme" value={themeId} />
      <input type="hidden" name="theme_colors" value={hidden} />
      <input type="hidden" name="primary_color" value="" />
      <div className="theme-gallery" role="radiogroup" aria-label="Theme">
        {THEMES.map(function (item) {
          return <ThemeCard theme={item} active={item.id === themeId} onPick={setThemeId} key={item.id} />
        })}
      </div>

      <button type="button" className="theme-customize-toggle" onClick={toggle} aria-expanded={open}>
        {toggleText}
      </button>

      {open && (
        <div className="theme-customize">
          <p className="field-hint">
            Change single colours of the {theme.name} theme. The panel shows your changes right away, in the mode you pick
            below. Every theme keeps its own changes. Empty colours use the theme.
          </p>
          <div className="theme-mode-tabs" role="tablist" aria-label="Mode">
            <button type="button" role="tab" aria-selected={mode === 'light'} className={lightClass} onClick={showLight}>
              {lightLabel}
            </button>
            <button type="button" role="tab" aria-selected={mode === 'dark'} className={darkClass} onClick={showDark}>
              {darkLabel}
            </button>
          </div>
          <div className="theme-color-list">
            {COLOR_TOKENS.map(function (token) {
              const value = colors[mode][token.id] || ''
              function onPick(hex: string) {
                setColor(token.id, hex)
              }
              function onType(event: React.ChangeEvent<HTMLInputElement>) {
                setColor(token.id, event.target.value)
              }
              function reset() {
                setColor(token.id, '')
              }
              return (
                <div className="theme-color-row" key={mode + '-' + token.id}>
                  <span className="theme-color-text">
                    <strong>{token.label}</strong>
                    <small>{token.hint}</small>
                  </span>
                  <span className="theme-color-inputs">
                    <ColorPicker value={value} fallback={theme[mode][token.id]} onChange={onPick} label={'Pick ' + token.label.toLowerCase()} />
                    <input value={value} onChange={onType} placeholder={theme[mode][token.id]} maxLength={7} aria-label={token.label + ' hex code'} />
                    {value !== '' && (
                      <button type="button" className="link-button" onClick={reset}>
                        Reset
                      </button>
                    )}
                  </span>
                </div>
              )
            })}
          </div>
          {changes > 0 && (
            <button type="button" className="link-button theme-reset-all" onClick={resetAll}>
              Reset all colours of {theme.name}
            </button>
          )}
        </div>
      )}

      {dirty && (
        <div className="unsaved-bar" role="status">
          <span>You have unsaved changes. The panel shows them, but nothing is saved yet.</span>
          <span className="unsaved-actions">
            <button type="button" className="button-secondary" onClick={undoChanges}>
              Undo changes
            </button>
            <button type="submit" className="button-primary">
              Save
            </button>
          </span>
        </div>
      )}
    </SettingsForm>
  )
}
