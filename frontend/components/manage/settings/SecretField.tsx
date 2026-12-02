'use client'

export default function SecretField({
  name,
  label,
  placeholder,
  hint,
  saved,
  savedText,
  removeLabel,
  removeHint,
}: {
  name: string
  label: string
  placeholder: string
  hint: string
  saved: boolean
  savedText: string
  removeLabel: string
  removeHint: string
}) {
  let fieldHint = hint
  let fieldPlaceholder = placeholder
  if (saved) {
    fieldHint = savedText
    fieldPlaceholder = 'Saved, leave empty to keep it'
  }
  return (
    <>
      <label>
        <span>{label}</span>
        <input name={name} type="password" autoComplete="off" placeholder={fieldPlaceholder} />
        <small className="field-hint">{fieldHint}</small>
      </label>
      {saved && (
        <label className="check-row hint-row">
          <input type="checkbox" name={'remove_' + name} />
          <span>
            <strong>{removeLabel}</strong>
            <small>{removeHint}</small>
          </span>
        </label>
      )}
    </>
  )
}
