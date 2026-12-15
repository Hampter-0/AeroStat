'use client'

import { useState } from 'react'

const KINDS = [
  { value: '', label: 'Doesn’t repeat' },
  { value: 'weekly', label: 'Every week' },
  { value: 'monthly', label: 'Every month' },
  { value: 'cron', label: 'Cron schedule' },
]

export default function RepeatFields({
  kind,
  cron,
  timezone,
  timezones,
}: {
  kind: string
  cron: string
  timezone: string
  timezones: string[]
}) {
  const [picked, setPicked] = useState(kind)

  let hint = 'A new window is planned each time one ends. Visitors see the next one on the status page.'
  if (picked === 'weekly') {
    hint = 'Every week on the same day and time as the start above. The length stays the same.'
  } else if (picked === 'monthly') {
    hint = 'Every month on the same day and time as the start above. In shorter months it moves to the last day.'
  } else if (picked === 'cron') {
    hint = 'When the next window starts. Five parts: minute, hour, day of month, month, day of week. For example 0 3 * * 0 is 03:00 every Sunday.'
  }

  return (
    <div className="repeat-fields">
      <div className="form-row">
        <label>
          <span>Repeats</span>
          <select name="repeat_kind" value={picked} onChange={function (event) { setPicked(event.target.value) }}>
            {KINDS.map(function (option) {
              return (
                <option value={option.value} key={option.value}>
                  {option.label}
                </option>
              )
            })}
          </select>
        </label>
        {picked !== '' && (
          <label>
            <span>In timezone</span>
            <select name="repeat_timezone" defaultValue={timezone}>
              {timezones.map(function (zone) {
                return (
                  <option value={zone} key={zone}>
                    {zone.replaceAll('_', ' ')}
                  </option>
                )
              })}
            </select>
          </label>
        )}
      </div>
      {picked === 'cron' && (
        <label>
          <span>Cron schedule</span>
          <input name="repeat_cron" defaultValue={cron} required placeholder="0 3 * * 0" spellCheck={false} autoComplete="off" />
        </label>
      )}
      {picked !== '' && <small className="field-hint">{hint}</small>}
    </div>
  )
}
