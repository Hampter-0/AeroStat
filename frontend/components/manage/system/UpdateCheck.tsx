'use client'

import { startTransition, useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { checkForUpdates, startUpdate } from '@/app/manage/(panel)/settings/actions'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import CopyButton from '@/components/manage/CopyButton'
import { UPDATE_COMMAND, UPDATER_DOCS } from '@/lib/update-command'
import type { VersionInfo } from '@/lib/version'
import type { UpdaterState } from '@/lib/updater'
import { updateRunning } from '@/lib/updater'
import { useResultToast } from '@/components/manage/toast/Toasts'
import UpdateProgress from './UpdateProgress'

const initialState: FormState = { error: null, success: null }
const JUST_NOW_SECONDS = 15 * 60

function InstallButton({ latest }: { latest: string }) {
  const [state, formAction, pending] = useActionState(startUpdate, initialState)
  useResultToast(state)
  const confirm = useConfirm()

  async function install() {
    const ok = await confirm({
      title: 'Update to v' + latest + '?',
      message: 'AeroStatus pulls the new images and restarts. The panel and the status page are away for a minute.',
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
  if (version.update_available && version.latest && updater && updater.available && isAdmin) {
    canInstall = true
  }
  let justFinished = false
  if (updater && updater.phase === 'done' && updater.finished_seconds !== null && updater.finished_seconds < JUST_NOW_SECONDS) {
    justFinished = true
  }
  let resultText = ''
  let failed = false
  if (updater && updater.phase === 'failed' && version.update_available) {
    failed = true
    resultText = 'The last update from the panel failed. AeroStatus still runs v' + version.current + '.'
  } else if (justFinished && version.update_available) {
    resultText =
      'The update finished, but AeroStatus still runs v' + version.current + '. Check whether AEROSTATUS_VERSION (or the older AEROSTAT_VERSION) in .env pins a version.'
  } else if (justFinished) {
    resultText = 'The update finished. AeroStatus now runs v' + version.current + '.'
  }

  let updaterOn = false
  if (updater && updater.available) {
    updaterOn = true
  }

  let buttonText = 'Check for updates'
  if (pending) {
    buttonText = 'Checking…'
  }

  if (updater && updateRunning(updater.phase)) {
    return <UpdateProgress from={version.current} to={version.latest} startPhase={updater.phase} />
  }

  return (
    <form action={formAction} className="update-check">
      <div className="update-check-info">
        <strong>AeroStatus v{version.current}</strong>
        <span>{statusText}</span>
        {checkedText && (
          <small>
            Last checked {checkedText}, {checkedAt}. New releases show up a few minutes after they are published, once the
            Docker images are built.
          </small>
        )}
        {resultText && !failed && <small>{resultText}</small>}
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
      {failed && (
        <div className="update-failed">
          <p className="form-error">{resultText}</p>
          {updater && updater.log && <pre tabIndex={0}>{updater.log}</pre>}
        </div>
      )}
    </form>
  )
}
