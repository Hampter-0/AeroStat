'use client'

import { useRouter } from 'next/navigation'
import { useEffect, useRef } from 'react'
import { useConfirm } from '@/components/manage/confirm/Confirm'

const GUARDED_FORMS = 'form.manage-form, form.asset-form'

function isPlainClick(event: MouseEvent) {
  return event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey
}

type Snapshot = Map<string, string>

const snapshots = new WeakMap<HTMLFormElement, Snapshot>()
let pending: { form: HTMLFormElement; values: Snapshot }[] = []

function guardedForm(target: EventTarget | null): HTMLFormElement | null {
  if (!(target instanceof Element)) {
    return null
  }
  let form: HTMLFormElement | null = null
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement || target instanceof HTMLButtonElement) {
    form = target.form
  }
  if (!form) {
    form = target.closest('form')
  }
  if (!form || !form.matches(GUARDED_FORMS) || form.closest('[data-unsaved-ignore]')) {
    return null
  }
  return form
}

function fieldValue(field: Element): string | null {
  if (field instanceof HTMLInputElement) {
    if (field.type === 'submit' || field.type === 'button' || field.type === 'reset' || field.type === 'image') {
      return null
    }
    if (field.type === 'checkbox' || field.type === 'radio') {
      return String(field.checked)
    }
    if (field.type === 'file') {
      const names: string[] = []
      for (const file of field.files || []) {
        names.push(file.name + ':' + file.size)
      }
      return names.join('|')
    }
    return field.value
  }
  if (field instanceof HTMLTextAreaElement) {
    return field.value
  }
  if (field instanceof HTMLSelectElement) {
    const picked: string[] = []
    for (const option of field.selectedOptions) {
      picked.push(option.value)
    }
    return picked.join('|')
  }
  return null
}

function readForm(form: HTMLFormElement): Snapshot {
  const values: Snapshot = new Map()
  const seen = new Map<string, number>()
  let unnamed = 0
  for (const field of form.elements) {
    const value = fieldValue(field)
    if (value === null) {
      continue
    }
    let key = ''
    if (field instanceof HTMLInputElement && (field.type === 'checkbox' || field.type === 'radio')) {
      key = field.name + '=' + field.value
    } else if ('name' in field && typeof field.name === 'string' && field.name !== '') {
      key = field.name
    } else if (field.id !== '') {
      key = '#' + field.id
    } else {
      key = '@' + unnamed
      unnamed = unnamed + 1
    }
    const count = seen.get(key) || 0
    seen.set(key, count + 1)
    if (count > 0) {
      key = key + '~' + count
    }
    values.set(key, value)
  }
  return values
}

function isEmpty(value: string): boolean {
  return value === '' || value === 'false'
}

function differs(before: Snapshot, now: Snapshot): boolean {
  for (const [key, value] of now) {
    const old = before.get(key)
    if (old === undefined) {
      if (!isEmpty(value)) {
        return true
      }
    } else if (old !== value) {
      return true
    }
  }
  for (const [key, old] of before) {
    if (!now.has(key) && !isEmpty(old)) {
      return true
    }
  }
  return false
}

function remember(event: Event) {
  const form = guardedForm(event.target)
  if (form && !snapshots.has(form)) {
    snapshots.set(form, readForm(form))
  }
}

function onSubmit(event: Event) {
  const form = guardedForm(event.target)
  if (form) {
    pending = pending.filter(function (item) {
      return item.form !== form
    })
    pending.push({ form: form, values: readForm(form) })
  }
}

function onReset(event: Event) {
  const form = guardedForm(event.target)
  if (form) {
    window.setTimeout(function () {
      snapshots.set(form, readForm(form))
    }, 0)
  }
}

function onToast(event: Event) {
  if (event instanceof CustomEvent && event.detail === 'success') {
    for (const item of pending) {
      snapshots.set(item.form, item.values)
    }
  }
  pending = []
}

export function watchForms(): () => void {
  document.addEventListener('pointerdown', remember, true)
  document.addEventListener('keydown', remember, true)
  document.addEventListener('focusin', remember, true)
  document.addEventListener('submit', onSubmit, true)
  document.addEventListener('reset', onReset, true)
  window.addEventListener('aerostatus:toast', onToast)
  return function () {
    document.removeEventListener('pointerdown', remember, true)
    document.removeEventListener('keydown', remember, true)
    document.removeEventListener('focusin', remember, true)
    document.removeEventListener('submit', onSubmit, true)
    document.removeEventListener('reset', onReset, true)
    window.removeEventListener('aerostatus:toast', onToast)
  }
}

export function formsChanged(): boolean {
  for (const form of document.querySelectorAll<HTMLFormElement>(GUARDED_FORMS)) {
    if (form.closest('[data-unsaved-ignore]')) {
      continue
    }
    const before = snapshots.get(form)
    if (before && differs(before, readForm(form))) {
      return true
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
  useEffect(function () {
    return watchForms()
  }, [])
  useLeaveGuard(true, formsChanged)
}
