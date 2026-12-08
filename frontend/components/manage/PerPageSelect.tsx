'use client'

import { useRouter } from 'next/navigation'

export default function PerPageSelect({ value, hrefs }: { value: number; hrefs: Record<number, string> }) {
  const router = useRouter()

  function change(event: React.ChangeEvent<HTMLSelectElement>) {
    const href = hrefs[Number(event.target.value)]
    if (href) {
      router.push(href)
    }
  }

  return (
    <label className="per-page">
      <span className="sr-only">Results per page</span>
      <select value={value} onChange={change}>
        {Object.keys(hrefs).map(function (option) {
          return (
            <option value={option} key={option}>
              {option} / page
            </option>
          )
        })}
      </select>
    </label>
  )
}
