'use client'

import { useState, type ReactNode } from 'react'
import { Search } from '@/components/icons'
import ClientPager from '@/components/manage/ClientPager'
import Table, { type Column } from '@/components/manage/Table'
import { DEFAULT_PER_PAGE } from '@/lib/activity'

export default function DataTable<T>({
  items,
  columns,
  rows,
  searchText,
  searchLabel,
  noun,
  nounPlural,
  emptyText,
  actions,
  className,
}: {
  items: T[]
  columns: Column[]
  rows: (items: T[]) => ReactNode
  searchText?: (item: T) => string
  searchLabel?: string
  noun: string
  nounPlural: string
  emptyText: string
  actions?: ReactNode
  className?: string
}) {
  const [query, setQuery] = useState('')
  const [page, setPage] = useState(1)
  const [perPage, setPerPage] = useState(DEFAULT_PER_PAGE)

  const needle = query.trim().toLowerCase()
  const shown: T[] = []
  for (const item of items) {
    if (needle === '' || !searchText || searchText(item).toLowerCase().includes(needle)) {
      shown.push(item)
    }
  }

  function changeQuery(event: React.ChangeEvent<HTMLInputElement>) {
    setQuery(event.target.value)
    setPage(1)
  }

  function changePerPage(value: number) {
    setPerPage(value)
    setPage(1)
  }

  const lastPage = Math.max(1, Math.ceil(shown.length / perPage))
  let currentPage = page
  if (currentPage > lastPage) {
    currentPage = lastPage
  }
  const first = (currentPage - 1) * perPage
  const pageItems = shown.slice(first, first + perPage)

  let countText = items.length + ' ' + nounPlural
  if (items.length === 1) {
    countText = '1 ' + noun
  }
  if (needle !== '') {
    countText = shown.length + ' of ' + items.length + ' ' + nounPlural
  }
  if (shown.length > 0) {
    countText = 'Showing ' + (first + 1) + ' to ' + (first + pageItems.length) + ' of ' + shown.length + ' ' + nounPlural
  }

  const itemLabel = nounPlural.charAt(0).toUpperCase() + nounPlural.slice(1)
  const pager = <ClientPager page={currentPage} lastPage={lastPage} perPage={perPage} itemLabel={itemLabel} onPage={setPage} onPerPage={changePerPage} />

  let empty = emptyText
  if (items.length > 0) {
    empty = 'No ' + nounPlural + ' match your search.'
  }

  return (
    <>
      <div className="table-toolbar">
        {searchText && (
          <label className="activity-search">
            <Search />
            <input value={query} onChange={changeQuery} placeholder="Search…" aria-label={searchLabel || 'Search ' + nounPlural} />
          </label>
        )}
        <span className="table-count">{countText}</span>
        {actions && <span className="table-toolbar-actions">{actions}</span>}
        {!actions && pager}
      </div>
      <Table columns={columns} className={className} empty={pageItems.length === 0 && empty}>
        {rows(pageItems)}
      </Table>
      {shown.length > 0 && (
        <div className="activity-bar">
          <p>{countText}</p>
          {pager}
        </div>
      )}
    </>
  )
}
