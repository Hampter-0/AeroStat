'use client'

import { startTransition, useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { checkForUpdates, startUpdate } from '@/app/manage/(panel)/settings/actions'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import CopyButton from '@/components/manage/CopyButton'
import { UPDATE_COMMAND, UPDATER_DOCS } from '@/lib/update-command'
import type { VersionInfo } from '@/lib/version'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export interface UpdaterState {
  available: boolean
  requested: boolean
  status: string | null
  log: string | null
}

function InstallButton({ latest }: { latest: string }) {
  const [state, formAction, pending] = useActionState(startUpdate, initialState)
  useResultToast(state)
  const confirm = useConfirm()

  async function install() {
    const ok = await confirm({
      title: 'Update to v' + latest + '?',
      message: 'AeroStat pulls the new images and restarts. The panel and the status page are away for a minute.',
      confirmText: 'Update now',
    })
    if (ok) {
      startTransition(function () {
        formAction()
      })
    }
  }

  let text = 'Update now'
  if (pending) {
    text = 'Starting…'
  }
  return (
    <button type="button" className="button-primary" onClick={install} disabled={pending}>
      {text}
    </button>
  )
}

export default function UpdateCheck({
  version,
  checkedText,
  checkedAt,
  updater,
  isAdmin,
}: {
  version: VersionInfo
  checkedText: string
  checkedAt: string
  updater: UpdaterState | null
  isAdmin: boolean
}) {
  const [state, formAction, pending] = useActionState(checkForUpdates, initialState)
  useResultToast(state)

  let statusText = 'Not checked yet'
  if (version.check_error) {
    statusText = version.check_error
  } else if (version.update_available) {
    statusText = 'v' + version.latest + ' is available'
  } else if (version.checked_at) {
    statusText = 'You are on the latest version'
  }

  let canInstall = false
  if (version.update_available && version.latest && updater && updater.available && !updater.requested && isAdmin) {
    canInstall = true
  }
  let updaterText = ''
  if (updater && updater.requested) {
    updaterText = 'The update starts in a few seconds.'
  } else if (updater && updater.status && updater.status.startsWith('running')) {
    updaterText = 'Updating now. AeroStat restarts in a moment.'
  } else if (updater && updater.status && updater.status.startsWith('failed')) {
    updaterText = 'The last update from the panel failed. Run the update command on the server to see why.'
  }

  let updaterOn = false
  if (updater && updater.available) {
    updaterOn = true
  }

  let buttonText = 'Check for updates'
  if (pending) {
    buttonText = 'Checking…'
  }

  return (
    <form action={formAction} className="update-check">
      <div className="update-check-info">
        <strong>AeroStat v{version.current}</strong>
        <span>{statusText}</span>
        {checkedText && (
          <small>
            Last checked {checkedText}, {checkedAt}. New releases show up a few minutes after they are published, once the
            Docker images are built.
          </small>
        )}
        {updaterText && <small>{updaterText}</small>}
        {updater && updaterOn && <small>Updates from the panel are on.</small>}
        {updater && !updaterOn && (
          <small>
            Updates from the panel are off.{' '}
            <a href={UPDATER_DOCS} target="_blank" rel="noreferrer">
              How to turn them on
            </a>
          </small>
        )}
        {version.update_available && version.release_url && (
          <a href={version.release_url} target="_blank" rel="noreferrer">
            See what&apos;s new in v{version.latest}
          </a>
        )}
      </div>
      <div className="update-check-actions">
        {canInstall && version.latest && <InstallButton latest={version.latest} />}
        {version.update_available && <CopyButton text={UPDATE_COMMAND} label="Copy update command" />}
        <button type="submit" className="button-secondary" disabled={pending}>
          {buttonText}
        </button>
      </div>
    </form>
  )
}
