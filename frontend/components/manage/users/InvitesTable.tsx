'use client'

import Link from 'next/link'
import { useTransition } from 'react'
import { withdrawInvite } from '@/app/manage/(panel)/users/actions'
import Table from '@/components/manage/Table'
import { useToast } from '@/components/manage/toast/Toasts'
import { formatDateTimeShort } from '@/lib/time'
import type { InviteRecord } from '@/lib/users'

function InviteRow({ invite, timezone }: { invite: InviteRecord; timezone: string }) {
  const [pending, startTransition] = useTransition()
  const toast = useToast()

  function withdraw() {
    startTransition(function () {
      withdrawInvite(invite.id).then(function (result) {
        if (result.error) {
          toast(result.error, 'error')
        } else {
          toast('Invite withdrawn', 'success')
        }
      })
    })
  }

  let access = 'No roles'
  if (invite.super_user) {
    access = 'Admin'
  } else if (invite.role_names.length > 0) {
    access = invite.role_names.join(', ')
  }

  let withdrawText = 'Withdraw'
  if (pending) {
    withdrawText = 'Withdrawing…'
  }

  return (
    <tr>
      <td className="invite-email">{invite.email}</td>
      <td>{access}</td>
      <td>{invite.invited_by_name}</td>
      <td className="delivery-time">{formatDateTimeShort(invite.expires_at, timezone)}</td>
      <td className="delivery-actions">
        <button type="button" className="link-button" onClick={withdraw} disabled={pending}>
          {withdrawText}
        </button>
      </td>
    </tr>
  )
}

export default function InvitesTable({ invites, timezone }: { invites: InviteRecord[]; timezone: string }) {
  return (
    <section className="manage-panel activity-panel">
      <div className="panel-heading invites-heading">
        <h2>Open invites</h2>
        <Link href="/manage/users/invite" className="link-button">
          Invite someone
        </Link>
      </div>
      <p className="logs-count delivery-count">They don’t have an account until they use their link. To send a new link, invite the same address again.</p>
      <Table columns={[{ label: 'Email' }, { label: 'Access' }, { label: 'Invited by' }, { label: 'Expires' }, { label: 'Actions', hidden: true }]} className="invites-table">
        {invites.map(function (invite) {
          return <InviteRow invite={invite} timezone={timezone} key={invite.id} />
        })}
      </Table>
    </section>
  )
}
