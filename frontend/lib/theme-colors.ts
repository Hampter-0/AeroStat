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
    id: 'midnight',
    name: 'Midnight',
    light: { background: '#f7f8fc', surface: '#eef0f8', highlight: '#e2e6f3', field: '#ffffff', border: '#d6d9e6', text: '#111526', text_soft: '#343a52', muted: '#687089', accent: '#2563eb', operational: '#13955a', degraded: '#b07d00', down: '#d93a49', maintenance: '#2563eb', minor: '#ca9a04', major: '#ea580c', critical: '#dc2626' },
    dark: { background: '#05070d', surface: '#0b0f1a', highlight: '#161d2e', field: '#121828', border: '#1d2436', text: '#e6e9f2', text_soft: '#c7cbd8', muted: '#8a91a6', accent: '#3b82f6', operational: '#34d399', degraded: '#fbbf24', down: '#f87171', maintenance: '#60a5fa', minor: '#facc15', major: '#fb923c', critical: '#f87171' },
  },
  {
    id: 'nord',
    name: 'Nord',
    light: { background: '#eceff4', surface: '#e5e9f0', highlight: '#d8dee9', field: '#f8f9fb', border: '#d0d6e1', text: '#2e3440', text_soft: '#3b4252', muted: '#5e6779', accent: '#5e81ac', operational: '#5e8a4a', degraded: '#a8812a', down: '#bf616a', maintenance: '#5e81ac', minor: '#c09a3d', major: '#c4703f', critical: '#bf616a' },
    dark: { background: '#2e3440', surface: '#3b4252', highlight: '#434c5e', field: '#434c5e', border: '#4c566a', text: '#eceff4', text_soft: '#e5e9f0', muted: '#a3abbb', accent: '#88c0d0', operational: '#a3be8c', degraded: '#ebcb8b', down: '#bf616a', maintenance: '#88c0d0', minor: '#ebcb8b', major: '#d08770', critical: '#bf616a' },
  },
  {
    id: 'dracula',
    name: 'Dracula',
    light: { background: '#fffbeb', surface: '#efeddc', highlight: '#cfcfde', field: '#fffbeb', border: '#dedccf', text: '#1f1f1f', text_soft: '#3a3a3a', muted: '#6c664b', accent: '#644ac9', operational: '#14710a', degraded: '#846e15', down: '#cb3a2a', maintenance: '#644ac9', minor: '#846e15', major: '#a34d14', critical: '#cb3a2a' },
    dark: { background: '#282a36', surface: '#21222c', highlight: '#44475a', field: '#343746', border: '#44475a', text: '#f8f8f2', text_soft: '#e6e6e0', muted: '#9ca0c2', accent: '#bd93f9', operational: '#50fa7b', degraded: '#f1fa8c', down: '#ff5555', maintenance: '#bd93f9', minor: '#f1fa8c', major: '#ffb86c', critical: '#ff5555' },
  },
  {
    id: 'solarized',
    name: 'Solarized',
    light: { background: '#fdf6e3', surface: '#eee8d5', highlight: '#e4ddc6', field: '#fffdf6', border: '#ddd5bc', text: '#073642', text_soft: '#38525a', muted: '#6b7f84', accent: '#268bd2', operational: '#738a00', degraded: '#b58900', down: '#dc322f', maintenance: '#268bd2', minor: '#b58900', major: '#cb4b16', critical: '#dc322f' },
    dark: { background: '#002b36', surface: '#073642', highlight: '#0d4250', field: '#0b404d', border: '#154b58', text: '#eee8d5', text_soft: '#c9cdc1', muted: '#8fa0a3', accent: '#268bd2', operational: '#859900', degraded: '#b58900', down: '#dc322f', maintenance: '#268bd2', minor: '#b58900', major: '#cb4b16', critical: '#dc322f' },
  },
  {
    id: 'gruvbox',
    name: 'Gruvbox',
    light: { background: '#fbf1c7', surface: '#f2e5bc', highlight: '#ebdbb2', field: '#f9f5d7', border: '#d5c4a1', text: '#3c3836', text_soft: '#504945', muted: '#7c6f64', accent: '#076678', operational: '#79740e', degraded: '#b57614', down: '#9d0006', maintenance: '#076678', minor: '#b57614', major: '#af3a03', critical: '#9d0006' },
    dark: { background: '#282828', surface: '#32302f', highlight: '#3c3836', field: '#3c3836', border: '#504945', text: '#ebdbb2', text_soft: '#d5c4a1', muted: '#a89984', accent: '#83a598', operational: '#b8bb26', degraded: '#fabd2f', down: '#fb4934', maintenance: '#83a598', minor: '#fabd2f', major: '#fe8019', critical: '#fb4934' },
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
  }
  if (accent && HEX.test(accent.toLowerCase())) {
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
  return css
}
