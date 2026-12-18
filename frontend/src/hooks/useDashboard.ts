import { useState, useEffect } from 'react';

export interface TunnelInfo {
  session_id: string;
  created_at: number;
  last_seen: number;
  total_requests: number;
  bytes_in: number;
  bytes_out: number;
  status: 'active' | 'idle';
}

export interface ServerHealth {
  status: string;
  uptime_secs: number;
  active_tunnels: number;
}

export interface ServerStats {
  active_sessions: number;
  total_requests: number;
  uptime_secs: number;
}

export interface RequestLog {
  timestamp: number;
  method: string;
  uri: string;
  status: number;
  latency_ms: number;
}

export const useDashboard = () => {
  const [tunnels, setTunnels] = useState<TunnelInfo[]>([]);
  const [stats, setStats] = useState<ServerStats | null>(null);
  const [serverHealth, setServerHealth] = useState<ServerHealth | null>(null);
  const [requests, setRequests] = useState<RequestLog[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const fetchData = async () => {
    try {
      setError(null);
      
      // Fetch all data in parallel
      const [tunnelsRes, statsRes, requestsRes, healthRes] = await Promise.all([
        fetch('/api/tunnels'),
        fetch('/api/stats'),
        fetch('/api/requests'),
        fetch('/api/health'),
      ]);

      if (!tunnelsRes.ok || !statsRes.ok || !requestsRes.ok || !healthRes.ok) {
        throw new Error('Failed to fetch dashboard data');
      }

      const [tunnelsData, statsData, requestsData, healthData] = await Promise.all([
        tunnelsRes.json(),
        statsRes.json(),
        requestsRes.json(),
        healthRes.json(),
      ]);

      setTunnels(tunnelsData);
      setStats(statsData);
      setRequests(requestsData);
      setServerHealth(healthData);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unknown error');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchData();
    
    // Refresh every 5 seconds
    const interval = setInterval(fetchData, 5000);
    return () => clearInterval(interval);
  }, []);

  return {
    tunnels,
    stats,
    serverHealth,
    requests,
    loading,
    error,
    refetch: fetchData,
  };
};
