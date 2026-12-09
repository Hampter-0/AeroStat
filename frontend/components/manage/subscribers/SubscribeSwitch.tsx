'use client'

import { useState, useTransition } from 'react'
import { useRouter } from 'next/navigation'
import { saveSubscribeSetting } from '@/app/manage/(panel)/subscribers/actions'
import { useToast } from '@/components/manage/toast/Toasts'

export default function SubscribeSwitch({ enabled, ready, canEdit }: { enabled: boolean; ready: boolean; canEdit: boolean }) {
  const router = useRouter()
  const toast = useToast()
  const [on, setOn] = useState(enabled)
  const [busy, startSaving] = useTransition()

  function change(event: React.ChangeEvent<HTMLInputElement>) {
    const next = event.target.checked
    setOn(next)
    startSaving(async function () {
      const result = await saveSubscribeSetting(next)
      if (result.error) {
        setOn(!next)
        toast(result.error, 'error')
        return
      }
      if (result.success) {
        toast(result.success, 'success')
      }
      router.refresh()
    })
  }

  let state = 'Off'
  if (on && ready) {
    state = 'On'
  } else if (on) {
    state = 'On, but not shown yet'
  }

  return (
    <div className="subscribe-setting">
      <div>
        <h2>Updates by email</h2>
        <p>
          Shows an Updates by email button on the status page. Visitors pick everything or some groups and confirm with a
          link. They get an email for every incident and maintenance you post, never for automatic checks.
        </p>
      </div>
      <div className="subscribe-setting-switch">
        <span>{state}</span>
        <label className="switch" title="Let visitors subscribe by email">
          <input type="checkbox" checked={on} onChange={change} disabled={!canEdit || busy} aria-label="Let visitors subscribe by email" />
          <span className="switch-track" />
        </label>
      </div>
    </div>
  )
}
