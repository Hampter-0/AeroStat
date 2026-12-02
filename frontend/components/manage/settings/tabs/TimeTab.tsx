import SettingsForm from '@/components/manage/settings/SettingsForm'
import { formatDateTimeLong } from '@/lib/time'

export default function TimeTab({ timezone, timezones }: { timezone: string; timezones: string[] }) {
  return (
      <section className="manage-panel">
        <h2>Time & region</h2>
        <SettingsForm>
          <label>
            <span>Timezone</span>
            <select key={'timezone-' + timezone} name="timezone" defaultValue={timezone}>
              {timezones.map(function (zone) {
                return (
                  <option value={zone} key={zone}>
                    {zone.replaceAll('_', ' ')}
                  </option>
                )
              })}
            </select>
            <small className="field-hint">
              All dates and times on the status page and in this panel use this timezone, and each uptime bar covers one day in it.
              Right now it is {formatDateTimeLong(new Date().toISOString(), timezone)}.
            </small>
          </label>
        </SettingsForm>
      </section>
  )
}
