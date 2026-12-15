import AnalyticsForm from '@/components/manage/settings/AnalyticsForm'
import PrivatePageForm from '@/components/manage/settings/PrivatePageForm'
import SettingsForm from '@/components/manage/settings/SettingsForm'
import TrustedProxiesForm from '@/components/manage/settings/TrustedProxiesForm'
import { defaultDescription, type SiteConfig } from '@/lib/branding'
import { value, type ManageSettings } from '@/lib/settings'

export default function GeneralTab({
  settings,
  defaults,
  isAdmin,
  seenIp,
  privatePage,
}: {
  settings: ManageSettings
  defaults: SiteConfig
  isAdmin: boolean
  seenIp: string | null
  privatePage: { enabled: boolean; has_password: boolean } | null
}) {
  return (
    <>
      <section className="manage-panel">
        <h2>General</h2>
        <SettingsForm>
          <label>
            <span>Site name</span>
            <input
              key={'site_name-' + value(settings, 'site_name')}
              name="site_name"
              defaultValue={value(settings, 'site_name')}
              maxLength={60}
              placeholder={defaults.siteName}
            />
            <small className="field-hint">Shown in the header, the browser tab and the footer.</small>
          </label>
          <label>
            <span>Description</span>
            <textarea
              key={'site_description-' + value(settings, 'site_description')}
              name="site_description"
              defaultValue={value(settings, 'site_description')}
              maxLength={200}
              rows={2}
              placeholder={defaultDescription(value(settings, 'site_name') || defaults.siteName)}
            />
            <small className="field-hint">Shown under the link when someone shares your status page, for example in Discord.</small>
          </label>
          <label>
            <span>Contact link</span>
            <input
              key={'contact_url-' + value(settings, 'contact_url')}
              name="contact_url"
              defaultValue={value(settings, 'contact_url')}
              placeholder="https://example.com/contact"
            />
            <small className="field-hint">A web page or a mailto: address. Leave empty to hide the Contact link.</small>
          </label>
          <div className="form-row">
            <label>
              <span>Company name</span>
              <input
                key={'company_name-' + value(settings, 'company_name')}
                name="company_name"
                defaultValue={value(settings, 'company_name')}
                maxLength={60}
                placeholder={value(settings, 'site_name') || defaults.siteName}
              />
            </label>
            <label>
              <span>Company website</span>
              <input
                key={'company_url-' + value(settings, 'company_url')}
                name="company_url"
                defaultValue={value(settings, 'company_url')}
                placeholder="https://example.com"
              />
            </label>
          </div>
          <small className="field-hint">
            Shown in the copyright line on the sign-in page, linking to your website. Empty uses the site name and the status
            page.
          </small>
          <label>
            <span>Status page address</span>
            <input
              key={'public_url-' + value(settings, 'public_url')}
              name="public_url"
              defaultValue={value(settings, 'public_url')}
              placeholder="https://status.example.com"
              disabled={!isAdmin}
            />
            <small className="field-hint">
              The address people use to open this status page. Notifications and password reset links point to it, and passkeys only
              work on this address. If you change it later, everyone has to add their passkeys again.
              {!isAdmin && ' Only an admin can change it.'}
            </small>
          </label>
        </SettingsForm>
      </section>
      {privatePage && (
        <section className="manage-panel">
          <h2>Private status page</h2>
          <PrivatePageForm key={String(privatePage.enabled) + '|' + String(privatePage.has_password)} enabled={privatePage.enabled} hasPassword={privatePage.has_password} />
        </section>
      )}
      <section className="manage-panel">
        <h2>Visitor statistics</h2>
        <AnalyticsForm key={value(settings, 'analytics_provider') + '|' + value(settings, 'analytics_id') + '|' + value(settings, 'analytics_url')} provider={value(settings, 'analytics_provider')} id={value(settings, 'analytics_id')} url={value(settings, 'analytics_url')} />
      </section>
      <section className="manage-panel">
        <h2>Reverse proxy</h2>
        <TrustedProxiesForm saved={value(settings, 'trusted_proxies')} seenIp={seenIp} isAdmin={isAdmin} />
      </section>
    </>
  )
}
