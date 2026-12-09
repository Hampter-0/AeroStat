'use client'

import { useActionState, useEffect, useRef, useState, type ChangeEvent } from 'react'
import type { FormState } from '@/app/manage/actions'
import { removeAvatar, uploadAvatar } from '@/app/manage/(panel)/profile/actions'
import Avatar from '@/components/manage/Avatar'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

export default function AvatarForm({
  userId,
  username,
  version,
}: {
  userId: number
  username: string
  version: number | null
}) {
  const [uploadState, uploadAction, uploading] = useActionState(uploadAvatar, initialState)
  useResultToast(uploadState)
  const { formRef: uploadFormRef, onSubmit: uploadSubmit } = useFormSubmit(uploadAction, uploadState)
  const [removeState, removeAction, removing] = useActionState(removeAvatar, initialState)
  useResultToast(removeState)
  const [picked, setPicked] = useState<{ url: string; after: FormState } | null>(null)
  const fileRef = useRef<HTMLInputElement>(null)

  useEffect(
    function () {
      return function () {
        if (picked) {
          URL.revokeObjectURL(picked.url)
        }
      }
    },
    [picked],
  )

  function onPick(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files && event.target.files[0]
    if (file) {
      setPicked({ url: URL.createObjectURL(file), after: uploadState })
    } else {
      setPicked(null)
    }
  }

  function cancelPick() {
    if (fileRef.current) {
      fileRef.current.value = ''
    }
    setPicked(null)
  }

  let pickedUrl: string | null = null
  if (picked && picked.after === uploadState) {
    pickedUrl = picked.url
  }

  let uploadText = 'Upload'
  if (uploading) {
    uploadText = 'Uploading…'
  }

  return (
    <div className="avatar-form">
      <div className="asset-preview-wrap avatar-preview-wrap">
        {pickedUrl && <img className="avatar" src={pickedUrl} alt="New photo preview" width={72} height={72} />}
        {!pickedUrl && <Avatar userId={userId} username={username} version={version} size={72} />}
        {pickedUrl && <span className="asset-preview-note">Not saved yet</span>}
      </div>
      <div className="asset-body">
        <small>PNG, JPG, WebP or GIF, up to 1 MB. Square works best.</small>
        <form ref={uploadFormRef} action={uploadAction} onSubmit={uploadSubmit} className="asset-form">
          <input ref={fileRef} type="file" name="file" accept="image/png,image/jpeg,image/webp,image/gif" onChange={onPick} required />
          <button type="submit" className="button-secondary" disabled={uploading}>
            {uploadText}
          </button>
          {pickedUrl && (
            <button type="button" className="link-button" onClick={cancelPick}>
              Cancel
            </button>
          )}
        </form>
        {version && (
          <form action={removeAction}>
            <button type="submit" className="link-button danger" disabled={removing}>
              Remove photo
            </button>
          </form>
        )}
      </div>
    </div>
  )
}
