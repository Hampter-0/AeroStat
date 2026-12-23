import Link from 'next/link'
import Panel from '@/components/manage/Panel'
import AssetUploader from '@/components/manage/settings/AssetUploader'
import SettingsForm from '@/components/manage/settings/SettingsForm'
import ThemeForm from '@/components/manage/settings/ThemeForm'
import type { SiteConfig } from '@/lib/branding'
import type { CodeTheme } from '@/lib/code-themes'
import { NOTICE_KINDS } from '@/lib/notices'
import { savedThemeColors, value, type ManageSettings } from '@/lib/settings'

function legacyAccent(settings: ManageSettings, defaults: SiteConfig): string {
  if (settings.values['theme_colors']) {
    return ''
  }
  if (value(settings, 'primary_color')) {
    return value(settings, 'primary_color')
  }
  if (defaults.customAccent) {
    return defaults.customAccent
  }
  return ''
}

function CodeThemeNotice({ themes }: { themes: CodeTheme[] }) {
  const styled = themes.filter(function (theme) {
    return theme.enabled && theme.css.trim() !== ''
  })
  if (styled.length === 0) {
    return null
  }
  let names = styled[0].name
  let verb = 'is'
  if (styled.length > 1) {
    names = styled
      .map(function (theme) {
        return theme.name
      })
      .join(', ')
    verb = 'are'
  }
  return (
    <p className="code-warning theme-notice">
      The code theme {names} {verb} on and {verb} adding CSS. Colours set there win over the theme you pick here, so a theme can
      look like it does nothing. Turn the code theme off under <Link href="/manage/settings?tab=code">Themes</Link> to see the theme as
      it is.
    </p>
  )
}

export default function AppearanceTab({
  settings,
  defaults,
  logoPreview,
  faviconPreview,
  codeThemes,
}: {
  settings: ManageSettings
  defaults: SiteConfig
  logoPreview: string | null
  faviconPreview: string | null
  codeThemes: CodeTheme[]
}) {
  return (
      <>
        <Panel
          title="Theme"
          intro="The colours of the status page and the panel. Every theme has a light and a dark version. Visitors still pick light, dark or their system setting."
        >
          <CodeThemeNotice themes={codeThemes} />
          <ThemeForm savedTheme={value(settings, 'theme')} savedColors={savedThemeColors(settings)} savedAccent={legacyAccent(settings, defaults)} />
        </Panel>
        <Panel title="Header" intro="The top of every page of the status page.">
          <SettingsForm>
            <input type="hidden" name="header_form" value="1" />
            <label className="check-row hint-row">
              <input type="checkbox" name="replace_header" value="true" defaultChecked={value(settings, 'replace_header') === 'true'} />
              <span>
                <strong>Replace the default header</strong>
                <small>
                  The header HTML of your <Link href="/manage/settings?tab=code">themes</Link> takes the place of the top bar with the
                  logo and links. Put <code>{'{{ subscribe_button }}'}</code> in it where the Updates by email button should go. Without
                  header HTML the default header stays.
                </small>
              </span>
            </label>
          </SettingsForm>
        </Panel>
        <Panel title="Footer">
          <SettingsForm>
            <input type="hidden" name="footer_form" value="1" />
            <label className="check-row hint-row">
              <input type="checkbox" name="hide_powered_by" value="true" defaultChecked={value(settings, 'hide_powered_by') === 'true'} />
              <span>
                <strong>Hide “Powered by AeroStatus”</strong>
                <small>Leaves out the line at the bottom of the status page.</small>
              </span>
            </label>
          </SettingsForm>
        </Panel>
        <Panel
          title="Notices on the status page"
          intro="The cards at the top of the status page. A hidden notice only leaves out the card: services still show their own status below."
        >
          <SettingsForm>
            <input type="hidden" name="notices_form" value="1" />
            <div className="permission-grid">
              {NOTICE_KINDS.map(function (kind) {
                const hidden = value(settings, 'hidden_notices').split(',')
                return (
                  <label className="check-row hint-row" key={kind.id}>
                    <input type="checkbox" name="show_notice" value={kind.id} defaultChecked={!hidden.includes(kind.id)} />
                    <span>
                      <strong>{kind.label}</strong>
                      <small>{kind.hint}</small>
                    </span>
                  </label>
                )
              })}
            </div>
          </SettingsForm>
        </Panel>
        <Panel title="Logo & favicon">
          <div className="asset-list">
            <AssetUploader
              name="logo"
              label="Logo"
              hint="Square works best. PNG, SVG, JPG or WebP, up to 1 MB."
              previewUrl={logoPreview}
              isCustom={settings.logo_version !== null}
            />
            <AssetUploader
              name="favicon"
              label="Favicon"
              hint="The icon in the browser tab. Square PNG, SVG or ICO, up to 1 MB."
              previewUrl={faviconPreview}
              isCustom={settings.favicon_version !== null}
            />
          </div>
        </Panel>
      </>
  )
}
