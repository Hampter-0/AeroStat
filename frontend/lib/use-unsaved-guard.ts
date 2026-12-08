'use client'

import { useRouter } from 'next/navigation'
import { useEffect, useRef } from 'react'
import { useConfirm } from '@/components/manage/confirm/Confirm'

const GUARDED_FORMS = 'form.manage-form, form.asset-form'

function isPlainClick(event: MouseEvent) {
  return event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey
}

function selectChanged(field: HTMLSelectElement): boolean {
  let hasDefault = false
  for (const option of field.options) {
    if (option.defaultSelected) {
      hasDefault = true
    }
  }
  for (let index = 0; index < field.options.length; index++) {
    const option = field.options[index]
    let wanted = option.defaultSelected
    if (!hasDefault && !field.multiple) {
      wanted = index === 0
    }
    if (option.selected !== wanted) {
      return true
    }
  }
  return false
}

function fieldChanged(field: Element): boolean {
  if (field.closest('[data-unsaved-ignore]')) {
    return false
  }
  if (field instanceof HTMLInputElement) {
    if (field.type === 'hidden' || field.type === 'submit' || field.type === 'button' || field.type === 'reset') {
      return false
    }
    if (field.type === 'checkbox' || field.type === 'radio') {
      return field.checked !== field.defaultChecked
    }
    if (field.type === 'file') {
      return field.files !== null && field.files.length > 0
    }
    return field.value !== field.defaultValue
  }
  if (field instanceof HTMLTextAreaElement) {
    return field.value !== field.defaultValue
  }
  if (field instanceof HTMLSelectElement) {
    return selectChanged(field)
  }
  return false
}

export function formsChanged(): boolean {
  for (const form of document.querySelectorAll<HTMLFormElement>(GUARDED_FORMS)) {
    if (form.closest('[data-unsaved-ignore]')) {
      continue
    }
    for (const field of form.elements) {
      if (fieldChanged(field)) {
        return true
      }
    }
  }
  return false
}

function useLeaveGuard(enabled: boolean, isDirty: () => boolean) {
  const confirm = useConfirm()
  const router = useRouter()
  const check = useRef(isDirty)

  useEffect(function () {
    check.current = isDirty
  })

  useEffect(
    function () {
      if (!enabled) {
        return
      }
      function onBeforeUnload(event: BeforeUnloadEvent) {
        if (!check.current()) {
          return
        }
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
        if (!check.current()) {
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
    [enabled, confirm, router],
  )
}

export function useUnsavedGuard(dirty: boolean) {
  useLeaveGuard(dirty, function () {
    return dirty
  })
}

export function useUnsavedFormsGuard() {
  useLeaveGuard(true, formsChanged)
}
