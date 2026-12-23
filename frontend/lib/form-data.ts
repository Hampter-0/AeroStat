import { errorMessage } from './manage'

export function text(formData: FormData, key: string): string {
  return String(formData.get(key) || '')
}

export function trimmedText(formData: FormData, key: string): string {
  return text(formData, key).trim()
}

/** Every value of a group of checkboxes with the same name. */
export function checkedValues(formData: FormData, key: string): string[] {
  return formData.getAll(key).map(String)
}

export function optionalNumber(formData: FormData, key: string): number | null {
  const value = trimmedText(formData, key)
  if (value === '') {
    return null
  }
  return Math.round(Number(value))
}

export function numberOr(formData: FormData, key: string, fallback: number): number {
  const value = optionalNumber(formData, key)
  if (value === null) {
    return fallback
  }
  return value
}

/** The answer of a form action when the backend refused it. */
export function failed(error: unknown): { error: string; success: null } {
  return { error: errorMessage(error), success: null }
}
