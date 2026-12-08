'use client'

import { useRouter } from 'next/navigation'
import { useEffect } from 'react'
import { useConfirm } from '@/components/manage/confirm/Confirm'

function isPlainClick(event: MouseEvent) {
  return event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey
}

export function useUnsavedGuard(dirty: boolean) {
  const confirm = useConfirm()
  const router = useRouter()

  useEffect(
    function () {
      if (!dirty) {
        return
      }

      function onBeforeUnload(event: BeforeUnloadEvent) {
        event.preventDefault()
        event.returnValue = ''
      }

      function onClick(event: MouseEvent) {
        if (event.defaultPrevented || !isPlainClick(event)) {
          return
        }
        let link: HTMLAnchorElement | null = null
        if (event.target instanceof Element) {
          link = event.target.closest('a')
        }
        if (!link || link.target === '_blank' || link.hasAttribute('download')) {
          return
        }
        const url = new URL(link.href, window.location.href)
        if (url.origin !== window.location.origin) {
          return
        }
        if (url.pathname === window.location.pathname && url.search === window.location.search) {
          return
        }
        event.preventDefault()
        event.stopPropagation()
        confirm({
          title: 'Leave without saving?',
          message: 'You have changes that are not saved yet. If you leave this page, they are lost.',
          confirmText: 'Leave without saving',
          cancelText: 'Keep editing',
          danger: true,
        }).then(function (ok) {
          if (ok) {
            window.removeEventListener('beforeunload', onBeforeUnload)
            router.push(url.pathname + url.search + url.hash)
          }
        })
      }

      window.addEventListener('beforeunload', onBeforeUnload)
      document.addEventListener('click', onClick, true)
      return function () {
        window.removeEventListener('beforeunload', onBeforeUnload)
        document.removeEventListener('click', onClick, true)
      }
    },
    [dirty, confirm, router],
  )
}
