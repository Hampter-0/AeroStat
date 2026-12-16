import { proxyDownload } from '@/lib/download-proxy'

export async function GET(_request: Request, { params }: { params: Promise<{ id: string }> }) {
  const { id } = await params
  return proxyDownload('/code-themes/' + encodeURIComponent(id) + '/export', 'theme')
}
