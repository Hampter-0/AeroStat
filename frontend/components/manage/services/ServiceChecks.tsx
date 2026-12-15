'use client'

import Link from 'next/link'
import { useState } from 'react'
import { testService } from '@/app/manage/(panel)/services/actions'
import { useToast } from '@/components/manage/toast/Toasts'
import type { CheckTest } from '@/lib/services'

function resultMessage(result: CheckTest): { text: string; ok: boolean } {
  let text = ''
  let ok = false
  if (result.status === 'online') {
    text = 'Up, ' + result.response_time + ' ms'
    ok = true
  } else if (result.status === 'starting') {
    text = 'Still starting, nothing saved yet'
  } else {
    text = 'Down, ' + result.response_time + ' ms'
  }
  if (result.status_code !== null) {
    text = text + ', status ' + result.status_code
  }
  if (result.status !== 'online' && result.status !== 'starting' && result.error) {
    text = text + '. ' + result.error.replace(/\.$/, '')
  }
  if (!result.saved && result.status !== 'starting') {
    text = text + '. Not saved, the service is paused.'
  }
  return { text: text, ok: ok }
}

export default function ServiceChecks({ serviceId, canTest, logHref }: { serviceId: string; canTest: boolean; logHref: string | null }) {
  const [testing, setTesting] = useState(false)
  const show = useToast()

  function runTest() {
    setTesting(true)
    testService(serviceId).then(function (answer) {
      setTesting(false)
      if (answer.error) {
        show(answer.error, 'error')
      } else if (answer.result) {
        const message = resultMessage(answer.result)
        if (message.ok) {
          show(message.text, 'success')
        } else {
          show(message.text, 'error')
        }
      }
    })
  }

  let testText = 'Test now'
  if (testing) {
    testText = 'Testing…'
  }

  let intro = 'Every check of this service is in the check log.'
  if (canTest) {
    intro = intro + ' Test now runs a check right away and saves it there too.'
  }

  return (
    <section className="manage-panel">
      <div className="panel-heading">
        <h2>Checks</h2>
        {canTest && (
          <button type="button" className="button-secondary" onClick={runTest} disabled={testing}>
            {testText}
          </button>
        )}
      </div>
      <p className="panel-intro">
        {intro}{' '}
        {logHref && (
          <Link href={logHref} className="link-button">
            Open the check log
          </Link>
        )}
      </p>
    </section>
  )
}
