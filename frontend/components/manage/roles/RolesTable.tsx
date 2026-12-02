'use client'

import Link from 'next/link'
import DataTable from '@/components/manage/DataTable'
import type { Role } from '@/lib/permissions'

const COLUMNS = [{ label: 'Role' }, { label: 'Handle' }, { label: 'Access' }, { label: 'Users' }, { label: 'Edit', hidden: true }]

function searchText(role: Role): string {
  return role.name + ' ' + role.handle
}

export default function RolesTable({ roles, openText }: { roles: Role[]; openText: string }) {
  function rows(items: Role[]) {
    return items.map(function (role) {
      let access = <span className="table-muted">{role.permissions.length} permissions</span>
      if (role.permissions.length === 1) {
        access = <span className="table-muted">1 permission</span>
      }
      return (
        <tr key={role.id}>
          <td>
            <strong>{role.name}</strong>
          </td>
          <td>
            <code>{role.handle}</code>
          </td>
          <td>{access}</td>
          <td className="table-muted">{role.users}</td>
          <td className="table-action">
            <Link href={'/manage/roles/' + role.id} className="button-secondary">
              {openText}
            </Link>
          </td>
        </tr>
      )
    })
  }

  return (
    <DataTable
      items={roles}
      columns={COLUMNS}
      rows={rows}
      searchText={searchText}
      noun="role"
      nounPlural="roles"
      emptyText="No roles yet."
      className="roles-table"
    />
  )
}
