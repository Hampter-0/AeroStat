'use client'

import { useActionState, useEffect, useRef, useState, type ChangeEvent } from 'react'
import type { FormState } from '@/app/manage/actions'
import { removeAsset, uploadAsset } from '@/app/manage/(panel)/settings/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

export default function AssetUploader({
  name,
  label,
  hint,
  previewUrl,
  isCustom,
  pageId,
}: {
  name: string
  label: string
  hint: string
  previewUrl: string | null
  isCustom: boolean
  /** The extra status page it is for. Without it, it is for the main page. */
  pageId?: number
}) {
  const [uploadState, uploadAction, uploading] = useActionState(uploadAsset, initialState)
  useResultToast(uploadState)
  const { formRef: uploadFormRef, onSubmit: uploadSubmit } = useFormSubmit(uploadAction, uploadState)
  const [removeState, removeAction, removing] = useActionState(removeAsset, initialState)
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
  let shown = previewUrl
  if (pickedUrl) {
    shown = pickedUrl
  }

  let uploadText = 'Upload'
  if (uploading) {
    uploadText = 'Uploading…'
  }

  let statusText = 'Using the default'
  if (isCustom) {
    statusText = 'Custom file'
  }

  return (
    <div className="asset-uploader">
      <div className="asset-preview-wrap">
        <div className="asset-preview">
          {shown && <img src={shown} alt={label + ' preview'} />}
          {!shown && <span>Default</span>}
        </div>
        {pickedUrl && <span className="asset-preview-note">Not saved yet</span>}
      </div>
      <div className="asset-body">
        <strong>{label}</strong>
        <small>
          {statusText}. {hint}
        </small>
        <form ref={uploadFormRef} action={uploadAction} onSubmit={uploadSubmit} className="asset-form">
          <input type="hidden" name="name" value={name} />
          {pageId && <input type="hidden" name="page_id" value={pageId} />}
          <input
            ref={fileRef}
            type="file"
            name="file"
            accept="image/png,image/jpeg,image/svg+xml,image/webp,image/gif,image/x-icon,.ico"
            onChange={onPick}
            required
          />
          <button type="submit" className="button-secondary" disabled={uploading}>
            {uploadText}
          </button>
          {pickedUrl && (
            <button type="button" className="link-button" onClick={cancelPick}>
              Cancel
            </button>
          )}
        </form>
        {isCustom && (
          <form action={removeAction}>
            <input type="hidden" name="name" value={name} />
            {pageId && <input type="hidden" name="page_id" value={pageId} />}
            <button type="submit" className="link-button danger" disabled={removing}>
              Remove and use the default
            </button>
          </form>
        )}
      </div>
    </div>
  )
}
