import SettingsForm from '@/components/manage/settings/SettingsForm'
import { value, type ManageSettings } from '@/lib/settings'

function slowOptions(current: string): { value: string; label: string }[] {
  const options = [
    { value: 'off', label: 'Off' },
    { value: '50', label: '50% slower' },
    { value: '200', label: '200% slower' },
    { value: '300', label: '300% slower' },
    { value: '500', label: '500% slower' },
  ]
  const known = options.some(function (option) {
    return option.value === current
  })
  if (current && !known) {
    options.push({ value: current, label: current + '% slower' })
  }
  return options
}

export default function MonitoringTab({ settings }: { settings: ManageSettings }) {
  return (
      <section className="manage-panel">
        <h2>Monitoring</h2>
        <SettingsForm>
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
          <label>
            <span>Warn when a service answers slower than usual</span>
            <select key={'slow_alert_percent-' + value(settings, 'slow_alert_percent')} name="slow_alert_percent" defaultValue={value(settings, 'slow_alert_percent')}>
              <option value="">{settings.defaults.slow_alert_percent}% slower (default)</option>
              {slowOptions(value(settings, 'slow_alert_percent')).map(function (option) {
                return (
                  <option value={option.value} key={option.value}>
                    {option.label}
                  </option>
                )
              })}
            </select>
            <small className="field-hint">
              Compares each check with the usual response time of the past week, and only counts at least 100 ms extra.
              Goes to Discord, email, the panel and a notice on the status page, with one message for everything that turns
              slow at the same time.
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
            A service counts as slow when this many of its last checks were slow, and is back to normal when fewer are.
            The default of 3 of the last 5 keeps a single hiccup quiet; 1 of the last 1 warns about every slow check.
          </small>
        </SettingsForm>
      </section>
  )
}
