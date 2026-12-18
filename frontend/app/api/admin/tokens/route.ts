import { forwardBackendRequest } from '@/lib/backendProxy';

export const dynamic = 'force-dynamic';

export function GET(request: Request) {
  return forwardBackendRequest(request, '/admin/tokens', true);
}

export function POST(request: Request) {
  return forwardBackendRequest(request, '/admin/tokens', true);
}
