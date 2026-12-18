import { forwardBackendRequest } from '@/lib/backendProxy';

export const dynamic = 'force-dynamic';

export function GET(request: Request) {
  return forwardBackendRequest(request, '/api/requests');
}
