import SettingsForm from '@/components/manage/settings/SettingsForm'
import { value, type ManageSettings } from '@/lib/settings'

export default function MonitoringTab({ settings }: { settings: ManageSettings }) {
  return (
      <section className="manage-panel">
        <h2>Monitoring</h2>
        <SettingsForm>
          <input type="hidden" name="monitoring_form" value="1" />
          <label>
            <span>Keep check history for (days)</span>
            <input
              key={'metrics_retention_days-' + value(settings, 'metrics_retention_days')}
              name="metrics_retention_days"
              type="number"
              min={7}
              max={3650}
              defaultValue={value(settings, 'metrics_retention_days')}
              placeholder={String(settings.defaults.metrics_retention_days)}
            />
            <small className="field-hint">
              Older checks are deleted once a day. The uptime percentage and the bars cover the last 60 days, so keep at least 60.
            </small>
          </label>
          <label>
            <span>Failed checks before a service is down</span>
            <input
              key={'down_after_checks-' + value(settings, 'down_after_checks')}
              name="down_after_checks"
              type="number"
              min={1}
              max={10}
              defaultValue={value(settings, 'down_after_checks')}
              placeholder={String(settings.defaults.down_after_checks)}
            />
            <small className="field-hint">
              Discord and email messages go out after this many failed checks in a row. 1 sends one right away, 2 keeps a
              single hiccup quiet.
            </small>
          </label>
          <div className="form-row">
            <label>
              <span>Slow checks</span>
              <input
                key={'slow_checks-' + value(settings, 'slow_checks')}
                name="slow_checks"
                type="number"
                min={1}
                max={10}
                defaultValue={value(settings, 'slow_checks')}
                placeholder={String(settings.defaults.slow_checks)}
              />
            </label>
            <label>
              <span>Out of the last</span>
              <input
                key={'slow_window-' + value(settings, 'slow_window')}
                name="slow_window"
                type="number"
                min={1}
                max={20}
                defaultValue={value(settings, 'slow_window')}
                placeholder={String(settings.defaults.slow_window)}
              />
            </label>
          </div>
          <small className="field-hint">
            A service counts as slow when this many of its last checks were above its own limit, and is back to normal
            when fewer are. Set the limit per service with Slow above (ms). The default of 3 of the last 5 keeps a single
            hiccup quiet. 1 of the last 1 warns about every slow check.
          </small>
          <label className="check-row hint-row">
            <input type="checkbox" name="block_private_checks" value="true" defaultChecked={value(settings, 'block_private_checks') === 'true'} />
            <span>
              <strong>Block private addresses</strong>
              <small>
                Checks can’t reach addresses on your own network, like 192.168.x.x, 10.x.x.x and localhost. Turn this on when people
                you don’t fully trust can add services. Cloud metadata addresses are always blocked.
              </small>
            </span>
          </label>
        </SettingsForm>
      </section>
  )
}
