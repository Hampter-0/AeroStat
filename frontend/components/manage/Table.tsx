import type { ReactNode } from 'react'

export interface Column {
  label: string
  hidden?: boolean
  className?: string
}

export default function Table({
  columns,
  className,
  scroll,
  empty,
  children,
}: {
  columns: Column[]
  className?: string
  scroll?: boolean
  empty?: ReactNode
  children: ReactNode
}) {
  let wrapClass = 'activity-table-wrap'
  if (scroll) {
    wrapClass = 'activity-table-wrap history-scroll'
  }
  let tableClass = 'activity-table'
  if (className) {
    tableClass = 'activity-table ' + className
  }

  return (
    <div className={wrapClass}>
      <table className={tableClass}>
        <thead>
          <tr>
            {columns.map(function (column) {
              let label: ReactNode = column.label
              if (column.hidden) {
                label = <span className="sr-only">{column.label}</span>
              }
              return (
                <th className={column.className} key={column.label}>
                  {label}
                </th>
              )
            })}
          </tr>
        </thead>
        <tbody>
          {empty && (
            <tr>
              <td colSpan={columns.length} className="manage-empty">
                {empty}
              </td>
            </tr>
          )}
          {children}
        </tbody>
      </table>
    </div>
  )
}
