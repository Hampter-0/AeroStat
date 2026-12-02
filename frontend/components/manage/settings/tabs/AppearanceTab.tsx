import AssetUploader from '@/components/manage/settings/AssetUploader'
import SettingsForm from '@/components/manage/settings/SettingsForm'
import ThemeForm from '@/components/manage/settings/ThemeForm'
import type { SiteConfig } from '@/lib/branding'
import { NOTICE_KINDS } from '@/lib/notices'
import { savedThemeColors, value, type ManageSettings } from '@/lib/settings'

export default function AppearanceTab({ settings, defaults, logoPreview, faviconPreview }: { settings: ManageSettings; defaults: SiteConfig; logoPreview: string | null; faviconPreview: string | null }) {
  return (
      <>
        <section className="manage-panel">
          <h2>Theme</h2>
          <p className="panel-intro">
            The colours of the status page and the panel. Every theme has a light and a dark version. Visitors still pick light, dark or
            their system setting.
          </p>
          <ThemeForm savedTheme={value(settings, 'theme')} savedColors={savedThemeColors(settings)} savedAccent={value(settings, 'primary_color') || defaults.customAccent || ''} />
        </section>
        <section className="manage-panel">
          <h2>Footer</h2>
          <SettingsForm>
            <input type="hidden" name="footer_form" value="1" />
            <label className="check-row hint-row">
              <input type="checkbox" name="hide_powered_by" value="true" defaultChecked={value(settings, 'hide_powered_by') === 'true'} />
              <span>
                <strong>Hide “Powered by AeroStat”</strong>
                <small>Leaves out the line at the bottom of the status page.</small>
              </span>
            </label>
          </SettingsForm>
        </section>
        <section className="manage-panel">
          <h2>Notices on the status page</h2>
          <p className="panel-intro">
            The cards at the top of the status page. A hidden notice only leaves out the card: services still show their own status
            below.
          </p>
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
        </section>
        <section className="manage-panel">
          <h2>Logo & favicon</h2>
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
        </section>
      </>
  )
}
