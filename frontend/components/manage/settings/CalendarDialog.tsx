'use client'

import { useTransition, type Ref } from 'react'
import { newCalendar, setCalendarHidden } from '@/app/manage/(panel)/settings/actions'
import { X } from '@/components/icons'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import { CopyField } from '@/components/manage/services/BadgeCard'
import { useToast } from '@/components/manage/toast/Toasts'

export default function CalendarDialog({
  dialogRef,
  address,
  siteName,
  hiddenServices,
  onClose,
}: {
  dialogRef: Ref<HTMLDialogElement>
  address: string | null
  siteName: string
  hiddenServices: boolean
  onClose: () => void
}) {
  const show = useToast()
  const confirm = useConfirm()
  const [busy, startBusy] = useTransition()

  function create() {
    startBusy(async function () {
      const result = await newCalendar()
      if (result.error) {
        show(result.error, 'error')
        return
      }
      show(result.success || 'Saved', 'success')
    })
  }

  function changeHidden(event: React.ChangeEvent<HTMLInputElement>) {
    const hidden = event.target.checked
    startBusy(async function () {
      const result = await setCalendarHidden(hidden)
      if (result.error) {
        show(result.error, 'error')
        return
      }
      show(result.success || 'Saved', 'success')
    })
  }

  function renew() {
    confirm({
      title: 'Make a new address?',
      message: 'The current address stops working right away. Everyone who added it has to add the new one.',
      confirmText: 'New address',
      danger: true,
    }).then(function (ok) {
      if (ok) {
        create()
      }
    })
  }

  let body = (
    <>
      <p className="field-hint">Turn the calendar on to get its address.</p>
      <div className="form-actions">
        <button type="button" className="button-primary" onClick={create} disabled={busy}>
          Turn on
        </button>
      </div>
    </>
  )
  if (address) {
    const webcal = address.replace(/^https?:\/\//, 'webcal://')
    const name = siteName + ' maintenance'
    const google = 'https://calendar.google.com/calendar/r?cid=' + encodeURIComponent(webcal)
    const outlook = 'https://outlook.live.com/calendar/0/addfromweb?url=' + encodeURIComponent(address) + '&name=' + encodeURIComponent(name)
    body = (
      <>
        <CopyField label="Calendar address" value={address} />
        <p className="field-hint">Anyone with this address can see your planned maintenance. Only share it with your team.</p>
        <div className="manage-form calendar-hidden">
          <label className="check-row hint-row">
            <input type="checkbox" checked={hiddenServices} onChange={changeHidden} disabled={busy} />
            <span>
              <strong>Show hidden services</strong>
              <small>Also put maintenance on services that are hidden from the status page in the calendar. Off is safer if the address ever leaks.</small>
            </span>
          </label>
        </div>
        <div className="calendar-apps">
          <a href={google} target="_blank" rel="noopener noreferrer" className="button-secondary">
            Google Calendar
          </a>
          <a href={outlook} target="_blank" rel="noopener noreferrer" className="button-secondary">
            Outlook
          </a>
          <a href={webcal} className="button-secondary">
            Apple Calendar
          </a>
        </div>
        <p className="field-hint">
          Other apps: add a calendar from a URL and paste the address. Calendar apps check for changes on their own schedule. Google can take up to a day.
        </p>
        <div className="form-actions">
          <button type="button" className="button-secondary" onClick={renew} disabled={busy}>
            New address
          </button>
        </div>
      </>
    )
  }

  return (
    <dialog ref={dialogRef} className="activity-dialog integration-dialog" aria-label="Calendar">
      <div className="activity-dialog-head">
        <div>
          <h2>Calendar</h2>
          <p>Planned maintenance in your team calendar. New, changed and cancelled maintenance shows up by itself.</p>
        </div>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close">
          <X />
        </button>
      </div>
      <div className="integration-dialog-body">{body}</div>
    </dialog>
  )
}
