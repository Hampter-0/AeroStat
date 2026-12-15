import { redirect } from 'next/navigation'
import UserForm from '@/components/manage/users/UserForm'
import { can, manageFetch, requireUser } from '@/lib/manage'
import type { InviteList, UsersResponse } from '@/lib/users'
import PageHeader from '@/components/manage/PageHeader'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'Invite user',
}

export default async function InviteUserPage() {
  const currentUser = await requireUser()
  if (!can(currentUser, 'users.create')) {
    redirect('/manage')
  }

  const data = await manageFetch<UsersResponse>('/users')
  const invites = await manageFetch<InviteList>('/users/invites')

  let description = 'Pick their roles and permissions now. They choose a username and password with the link, which works once, for 7 days.'
  if (!invites.email_ready) {
    description = description + ' Email is not set up, so you get the link to send yourself.'
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/users" label="Users" />
      <PageHeader title="Invite user" description={description} />
      <UserForm user={null} roles={data.roles} groups={data.permission_groups} actor={currentUser} isSelf={false} invite emailReady={invites.email_ready} />
    </div>
  )
}
