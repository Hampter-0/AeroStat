'use client'

import { useState } from 'react'
import { Arrow, Check } from '@/components/icons'
import ColorPicker from '@/components/manage/settings/ColorPicker'
import SettingsForm from '@/components/manage/settings/SettingsForm'
import { COLOR_TOKENS, THEMES, allOverrides, findTheme, type Theme, type ThemeMode } from '@/lib/theme-colors'

const HEX = /^#[0-9a-fA-F]{6}$/

type Colors = Record<ThemeMode, Record<string, string>>
type AllColors = Record<string, Colors>

function startValues(saved: unknown, themeId: string, accent: string): AllColors {
  const values: AllColors = {}
  for (const [id, colors] of Object.entries(allOverrides(saved, themeId))) {
    values[id] = { light: { ...(colors.light || {}) }, dark: { ...(colors.dark || {}) } }
  }
  if (HEX.test(accent)) {
    const current = values[themeId] || { light: {}, dark: {} }
    for (const mode of ['light', 'dark'] as ThemeMode[]) {
      if (!current[mode].accent) {
        current[mode].accent = accent.toLowerCase()
      }
    }
    values[themeId] = current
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
      <input type="radio" name="theme" value={theme.id} checked={active} onChange={pick} />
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
  const [themeId, setThemeId] = useState(findTheme(savedTheme).id)
  const [mode, setMode] = useState<ThemeMode>('light')
  const [all, setAll] = useState(startValues(savedColors, findTheme(savedTheme).id, savedAccent))
  const [open, setOpen] = useState(false)
  const theme = findTheme(themeId)
  const colors: Colors = all[themeId] || { light: {}, dark: {} }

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

  function showLight() {
    setMode('light')
  }

  function showDark() {
    setMode('dark')
  }

  function toggle() {
    setOpen(!open)
  }

  function shown(id: string): string {
    const value = colors[mode][id]
    if (value && HEX.test(value)) {
      return value
    }
    return theme[mode][id]
  }

  const saved: AllColors = {}
  for (const [id, themeColors] of Object.entries(all)) {
    const clean = cleanColors(themeColors)
    if (countChanges(clean) > 0) {
      saved[id] = clean
    }
  }
  let hidden = ''
  if (Object.keys(saved).length > 0) {
    hidden = JSON.stringify(saved)
  }
  const clean = cleanColors(colors)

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

  function toneStyle(id: string): React.CSSProperties {
    return { '--tone': shown(id), '--tone-text': 'color-mix(in srgb,' + shown(id) + ' 72%,' + shown('text') + ')' } as React.CSSProperties
  }
  const accentStyle = { '--preview': shown('accent') } as React.CSSProperties

  const previewStyle = {
    background: shown('background'),
    borderColor: shown('border'),
    color: shown('text'),
  }
  const cardStyle = {
    background: shown('surface'),
    borderColor: shown('border'),
  }

  return (
    <SettingsForm>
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
          <p className="field-hint">Change single colours of the {theme.name} theme. Every theme keeps its own changes. Empty colours use the theme.</p>
          <div className="theme-mode-tabs" role="tablist" aria-label="Mode">
            <button type="button" role="tab" aria-selected={mode === 'light'} className={lightClass} onClick={showLight}>
              Light
            </button>
            <button type="button" role="tab" aria-selected={mode === 'dark'} className={darkClass} onClick={showDark}>
              Dark
            </button>
          </div>
          <div className="theme-colors">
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
            <div className="theme-preview" style={previewStyle} aria-hidden="true">
              <div className="theme-preview-card" style={cardStyle}>
                <strong>Live Status</strong>
                <span style={{ color: shown('muted') }}>Uptime over the past 60 days</span>
                <div className="theme-preview-rows">
                  <span style={{ color: shown('operational') }}>● Operational</span>
                  <span style={{ color: shown('degraded') }}>● Slower than usual</span>
                  <span style={{ color: shown('down') }}>● Down</span>
                  <span style={{ color: shown('maintenance') }}>● Maintenance</span>
                </div>
                <div className="theme-preview-badges">
                  <span className="state-badge" style={toneStyle('minor')}>
                    Minor
                  </span>
                  <span className="state-badge" style={toneStyle('major')}>
                    Major
                  </span>
                  <span className="state-badge" style={toneStyle('critical')}>
                    Critical
                  </span>
                </div>
                <div className="theme-preview-actions" style={accentStyle}>
                  <span className="link-button" style={{ color: shown('muted') }}>
                    View details <Arrow />
                  </span>
                  <span className="color-preview-button">Button</span>
                  <span className="color-preview-chip">Active</span>
                  <span className="theme-preview-selected" style={{ background: shown('highlight'), color: shown('text') }}>
                    Selected
                  </span>
                </div>
                <span className="theme-preview-field" style={{ background: shown('field'), borderColor: shown('border'), color: shown('text_soft') }}>
                  A field
                </span>
              </div>
            </div>
          </div>
          {changes > 0 && (
            <button type="button" className="link-button theme-reset-all" onClick={resetAll}>
              Reset all changes
            </button>
          )}
        </div>
      )}
    </SettingsForm>
  )
}
