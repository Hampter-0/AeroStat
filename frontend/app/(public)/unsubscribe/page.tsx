import { LinkGoneCard, UnsubscribeCard } from '@/components/status/SubscriptionCards'

export const metadata = {
  title: 'Unsubscribe',
  robots: { index: false },
}

async function lookup(token: string): Promise<string | null> {
  try {
    const res = await fetch(process.env.API_URL + '/api/unsubscribe/' + encodeURIComponent(token), { cache: 'no-store' })
    if (!res.ok) {
      return null
    }
    const body = await res.json()
    return body.email
  } catch {
    return null
  }
}

export default async function UnsubscribePage({ searchParams }: { searchParams: Promise<{ token?: string }> }) {
  const { token } = await searchParams
  let email: string | null = null
  if (token) {
    email = await lookup(token)
  }
  if (!token || !email) {
    return <LinkGoneCard title="Already unsubscribed" message="This link no longer belongs to a subscription. You get no more updates at this address." />
  }
  return <UnsubscribeCard token={token} email={email} />
}
