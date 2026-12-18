import { forwardBackendRequest } from '@/lib/backendProxy';

export const dynamic = 'force-dynamic';

export function POST(request: Request) {
  return forwardBackendRequest(request, '/admin/tokens/revoke', true);
}
