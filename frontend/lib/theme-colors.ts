export type ThemeMode = 'light' | 'dark'

export type ThemeColors = Partial<Record<ThemeMode, Record<string, string>>>

export type ThemeOverrides = Record<string, ThemeColors>

export interface ColorToken {
  id: string
  label: string
  hint: string
  status: string | null
  tone: string | null
  vars: string[]
}

export interface Theme {
  id: string
  name: string
  light: Record<string, string>
  dark: Record<string, string>
  css?: string
}

export const COLOR_TOKENS: ColorToken[] = [
  { id: 'background', label: 'Background', hint: 'Behind everything', status: null, tone: null, vars: ['--panel-soft'] },
  { id: 'surface', label: 'Cards and sidebar', hint: 'Cards, the panel sidebar and menus', status: null, tone: null, vars: ['--panel'] },
  { id: 'highlight', label: 'Hover and selected', hint: 'The selected menu item and things you point at', status: null, tone: null, vars: ['--nav-active'] },
  { id: 'field', label: 'Fields', hint: 'Inputs, dropdowns and table heads', status: null, tone: null, vars: ['--field', '--table-head', '--chip-bg'] },
  { id: 'border', label: 'Borders', hint: 'Lines around cards and fields', status: null, tone: null, vars: ['--border', '--border-soft'] },
  { id: 'text', label: 'Text', hint: 'Titles and normal text', status: null, tone: null, vars: ['--text'] },
  { id: 'text_soft', label: 'Soft text', hint: 'Longer texts like update messages', status: null, tone: null, vars: ['--text-soft'] },
  { id: 'muted', label: 'Muted text', hint: 'Hints, times and labels', status: null, tone: null, vars: ['--muted'] },
  { id: 'accent', label: 'Accent', hint: 'Buttons, links and the selected item. Emails use the light one', status: null, tone: null, vars: ['--blue'] },
  { id: 'operational', label: 'Operational', hint: 'Services that are up, resolved incidents', status: 'success', tone: 'green', vars: ['--green', '--success', '--success-text'] },
  { id: 'degraded', label: 'Degraded and slow', hint: 'Slow services and planned maintenance', status: 'warning', tone: 'amber', vars: ['--amber', '--warning', '--warning-text'] },
  { id: 'down', label: 'Down', hint: 'Services that are down', status: 'danger', tone: 'red', vars: ['--red', '--danger-text'] },
  { id: 'maintenance', label: 'Maintenance', hint: 'Maintenance in progress', status: 'info', tone: 'blue', vars: ['--info'] },
  { id: 'minor', label: 'Minor incident', hint: 'Incidents with minor severity', status: null, tone: 'minor', vars: [] },
  { id: 'major', label: 'Major incident', hint: 'Incidents with major severity', status: null, tone: 'major', vars: [] },
  { id: 'critical', label: 'Critical incident', hint: 'Incidents with critical severity', status: null, tone: 'critical', vars: [] },
]

export const THEMES: Theme[] = [
  {
    id: 'default',
    name: 'Default',
    light: { background: '#ffffff', surface: '#f4f5fb', highlight: '#e8eaf3', field: '#ffffff', border: '#dcdee6', text: '#18181b', text_soft: '#3f3f46', muted: '#71717b', accent: '#1678c2', operational: '#16a85b', degraded: '#bf8700', down: '#e5484d', maintenance: '#1678c2', minor: '#eab308', major: '#f97316', critical: '#ef4444' },
    dark: { background: '#10121e', surface: '#161827', highlight: '#222432', field: '#222432', border: '#2e303d', text: '#e4e4e7', text_soft: '#d4d4d8', muted: '#9f9fa9', accent: '#1678c2', operational: '#3fb950', degraded: '#d29922', down: '#f85149', maintenance: '#4493f8', minor: '#eab308', major: '#f97316', critical: '#ef4444' },
  },
  {
    id: 'nord',
    name: 'Nord',
    light: { background: '#eceff4', surface: '#e5e9f0', highlight: '#d8dee9', field: '#f8f9fb', border: '#d0d6e1', text: '#2e3440', text_soft: '#3b4252', muted: '#5e6779', accent: '#5e81ac', operational: '#5e8a4a', degraded: '#a8812a', down: '#bf616a', maintenance: '#5e81ac', minor: '#c09a3d', major: '#c4703f', critical: '#bf616a' },
    dark: { background: '#2e3440', surface: '#3b4252', highlight: '#434c5e', field: '#434c5e', border: '#4c566a', text: '#eceff4', text_soft: '#e5e9f0', muted: '#a3abbb', accent: '#88c0d0', operational: '#a3be8c', degraded: '#ebcb8b', down: '#bf616a', maintenance: '#88c0d0', minor: '#ebcb8b', major: '#d08770', critical: '#bf616a' },
  },
  {
    id: 'hampternom',
    name: 'Hampternom',
    light: { background: '#ffffff', surface: '#f5f5fc', highlight: '#e8e9f8', field: '#ffffff', border: '#dcdef0', text: '#161827', text_soft: '#363a52', muted: '#646987', accent: '#5b63d3', operational: '#16a85b', degraded: '#bf8700', down: '#e5484d', maintenance: '#1678c2', minor: '#eab308', major: '#f97316', critical: '#ef4444' },
    dark: { background: '#11131f', surface: '#161827', highlight: '#262838', field: '#1a1c2b', border: '#2a2c40', text: '#eceef7', text_soft: '#d2d5e6', muted: '#a9aec6', accent: '#a3aaf0', operational: '#3fb950', degraded: '#d29922', down: '#f85149', maintenance: '#4493f8', minor: '#eab308', major: '#f97316', critical: '#ef4444' },
    css: ":root{font-family:'League Spartan',system-ui,sans-serif;letter-spacing:0.3px}body,button,input,select,textarea{font-family:inherit}h1,h2,h3{letter-spacing:0}:root[data-theme=\"dark\"] .button-primary{color:#11131f}:root[data-theme=\"dark\"] .button-primary:hover{border-color:color-mix(in srgb,var(--blue) 80%,#fff);background:color-mix(in srgb,var(--blue) 80%,#fff);filter:none}",
  },
]

export const DEFAULT_THEME = 'default'

const HEX = /^#[0-9a-f]{6}$/

export function findTheme(id: string): Theme {
  const found = THEMES.find(function (theme) {
    return theme.id === id
  })
  if (found) {
    return found
  }
  return THEMES[0]
}

function block(colors: Record<string, string>): string {
  const lines: string[] = []
  for (const token of COLOR_TOKENS) {
    const value = colors[token.id]
    if (!value || !HEX.test(value)) {
      continue
    }
    for (const name of token.vars) {
      lines.push(name + ':' + value)
    }
    if (token.status) {
      lines.push('--' + token.status + '-bg:color-mix(in srgb,' + value + ' 15%,transparent)')
      lines.push('--' + token.status + '-border:color-mix(in srgb,' + value + ' 45%,transparent)')
    }
    if (token.tone) {
      lines.push('--tone-' + token.tone + ':' + value)
      lines.push('--tone-' + token.tone + '-text:color-mix(in srgb,' + value + ' 72%,var(--text))')
    }
    if (token.id === 'surface') {
      lines.push('--panel-hover:color-mix(in srgb,' + value + ' 90%,var(--text))')
      lines.push('--nav-active:color-mix(in srgb,' + value + ' 86%,var(--text))')
    }
    if (token.id === 'highlight') {
      lines.push('--panel-hover:color-mix(in srgb,' + value + ' 60%,var(--panel))')
    }
    if (token.id === 'muted') {
      lines.push('--subtle:color-mix(in srgb,' + value + ' 70%,var(--panel-soft))')
      lines.push('--tone-gray:' + value)
      lines.push('--tone-gray-text:' + value)
    }
    if (token.id === 'border') {
      lines.push('--faint:color-mix(in srgb,' + value + ' 75%,var(--muted))')
    }
  }
  return lines.join(';')
}

function merged(themeId: string, mode: ThemeMode, colors: ThemeColors, accent: string | null): Record<string, string> {
  let base: Record<string, string> = {}
  if (themeId !== DEFAULT_THEME) {
    base = { ...findTheme(themeId)[mode] }
  } else if (accent && HEX.test(accent.toLowerCase())) {
    base.accent = accent.toLowerCase()
  }
  return { ...base, ...(colors[mode] || {}) }
}

function isColors(value: unknown): value is ThemeColors {
  return typeof value === 'object' && value !== null && ('light' in value || 'dark' in value)
}

export function allOverrides(saved: unknown, themeId: string): ThemeOverrides {
  if (isColors(saved)) {
    return { [themeId]: saved }
  }
  if (typeof saved === 'object' && saved !== null) {
    return saved as ThemeOverrides
  }
  return {}
}

export function overridesFor(saved: unknown, themeId: string): ThemeColors {
  return allOverrides(saved, themeId)[themeId] || {}
}

export function previewCss(themeId: string, colors: ThemeColors): string {
  const theme = findTheme(themeId)
  const light = block({ ...theme.light, ...(colors.light || {}) })
  const dark = block({ ...theme.dark, ...(colors.dark || {}) })
  return ':root{' + light + '}:root[data-theme="dark"]{' + dark + '}' + (theme.css || '')
}

export function themeCss(themeId: string, colors: ThemeColors, accent: string | null): string {
  let css = ''
  const light = block(merged(themeId, 'light', colors, accent))
  if (light) {
    css = css + ':root{' + light + '}'
  }
  const dark = block(merged(themeId, 'dark', colors, accent))
  if (dark) {
    css = css + ':root[data-theme="dark"]{' + dark + '}'
  }
  if (themeId !== DEFAULT_THEME) {
    const extra = findTheme(themeId).css
    if (extra) {
      css = css + extra
    }
  }
  return css
}
