import { redirect } from 'next/navigation'
import UserForm from '@/components/manage/users/UserForm'
import { can, manageFetch, requireUser } from '@/lib/manage'
import type { UsersResponse } from '@/lib/users'
import PageHeader from '@/components/manage/PageHeader'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'Create user',
}

export default async function NewUserPage() {
  const currentUser = await requireUser()
  if (!can(currentUser, 'users.create')) {
    redirect('/manage')
  }

  const data = await manageFetch<UsersResponse>('/users')

  return (
    <div className="manage-page">
      <BackLink href="/manage/users" label="Users" />
      <PageHeader title="Create user" description="They sign in with this username or email address and the password you set." />
      <UserForm user={null} roles={data.roles} groups={data.permission_groups} actor={currentUser} isSelf={false} />
    </div>
  )
}
