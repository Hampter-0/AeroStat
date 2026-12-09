import { ConfirmCard, LinkGoneCard } from '@/components/status/SubscriptionCards'

export const metadata = {
  title: 'Confirm your subscription',
  robots: { index: false },
}

export default async function ConfirmPage({ searchParams }: { searchParams: Promise<{ token?: string }> }) {
  const { token } = await searchParams
  if (!token) {
    return <LinkGoneCard title="This link is not complete" message="Open the link from the email again, or copy the whole address into your browser." />
  }
  return <ConfirmCard token={token} />
}
