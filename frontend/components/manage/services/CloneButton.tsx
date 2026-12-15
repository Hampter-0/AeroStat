'use client'

import { useRouter } from 'next/navigation'
import { useTransition } from 'react'
import { cloneService } from '@/app/manage/(panel)/services/actions'
import { useToast } from '@/components/manage/toast/Toasts'

export default function CloneButton({ serviceId }: { serviceId: string }) {
  const router = useRouter()
  const show = useToast()
  const [pending, start] = useTransition()

  function copy() {
    start(async function () {
      const result = await cloneService(serviceId)
      if (result.error || !result.id) {
        show(result.error || 'Could not copy the service', 'error')
        return
      }
      show('Copy made. Change what you need and save.', 'success')
      router.push('/manage/services/' + encodeURIComponent(result.id) + '?tab=settings')
    })
  }

  return (
    <button type="button" className="button-secondary" onClick={copy} disabled={pending}>
      Clone
    </button>
  )
}
