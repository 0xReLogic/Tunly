'use client';

import { useEffect, useState } from 'react';
import type { ServerHealth, TunnelInfo } from '../hooks/useDashboard';

interface TunnelHealth {
  session_id: string;
  healthy: boolean;
  connection_state: string;
  last_seen_secs_ago: number;
  error_rate: number;
  sampled_requests: number;
  uptime_secs: number;
}

interface MetricBarItem {
  label: string;
  value: number;
  displayValue: string;
  color: string;
}

const cardClass =
  'rounded-lg border border-slate-200 bg-white p-5 shadow-sm dark:border-slate-800 dark:bg-slate-900';

function formatNumber(value: number): string {
  return new Intl.NumberFormat().format(Math.round(value));
}

function formatBytes(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const index = Math.min(Math.floor(Math.log(value) / Math.log(1024)), units.length - 1);
  return `${(value / Math.pow(1024, index)).toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}

function formatDuration(seconds: number): string {
  const days = Math.floor(seconds / 86_400);
  const hours = Math.floor((seconds % 86_400) / 3_600);
  const minutes = Math.floor((seconds % 3_600) / 60);
  return days > 0 ? `${days}d ${hours}h` : hours > 0 ? `${hours}h ${minutes}m` : `${minutes}m`;
}

function parsePrometheusMetrics(text: string): Record<string, number> {
  const metrics: Record<string, number> = {};
  for (const line of text.split(/\r?\n/)) {
    const match = line.match(
      /^([a-zA-Z_:][a-zA-Z0-9_:]*)\s+([+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)$/,
    );
    if (match) {
      const value = Number(match[2]);
      if (Number.isFinite(value)) metrics[match[1]] = value;
    }
  }
  return metrics;
}

function MetricBars({ items }: { items: MetricBarItem[] }) {
  const maxValue = Math.max(1, ...items.map((item) => item.value));

  return (
    <div className="space-y-4">
      {items.map((item) => (
        <div key={item.label}>
          <div className="mb-1 flex justify-between gap-4 text-sm">
            <span className="text-slate-600 dark:text-slate-300">{item.label}</span>
            <span className="font-mono font-medium text-slate-900 dark:text-white">
              {item.displayValue}
            </span>
          </div>
          <div className="h-2 overflow-hidden rounded-full bg-slate-100 dark:bg-slate-800">
            <div
              className={`h-full rounded-full ${item.color}`}
              style={{ width: `${item.value > 0 ? Math.max(3, (item.value / maxValue) * 100) : 0}%` }}
            />
          </div>
        </div>
      ))}
    </div>
  );
}

export function HealthMetricsPanel({ tunnels }: { tunnels: TunnelInfo[] }) {
  const [serverHealth, setServerHealth] = useState<ServerHealth | null>(null);
  const [tunnelHealth, setTunnelHealth] = useState<TunnelHealth | null>(null);
  const [metrics, setMetrics] = useState<Record<string, number> | null>(null);
  const [selectedTunnelId, setSelectedTunnelId] = useState('');
  const [healthError, setHealthError] = useState<string | null>(null);
  const [tunnelError, setTunnelError] = useState<string | null>(null);
  const [metricsError, setMetricsError] = useState<string | null>(null);
  const [updatedAt, setUpdatedAt] = useState<Date | null>(null);

  useEffect(() => {
    if (tunnels.length === 0) {
      setSelectedTunnelId('');
    } else if (!tunnels.some((tunnel) => tunnel.session_id === selectedTunnelId)) {
      setSelectedTunnelId(tunnels[0].session_id);
    }
  }, [selectedTunnelId, tunnels]);

  useEffect(() => {
    let active = true;

    const refresh = async () => {
      const [healthResult, metricsResult] = await Promise.allSettled([
        fetch('/api/health', { cache: 'no-store' }),
        fetch('/api/metrics', { cache: 'no-store' }),
      ]);

      if (!active) return;

      if (healthResult.status === 'fulfilled' && healthResult.value.ok) {
        setServerHealth(await healthResult.value.json());
        setHealthError(null);
      } else {
        setHealthError('Unable to load server health.');
      }

      if (metricsResult.status === 'fulfilled' && metricsResult.value.ok) {
        setMetrics(parsePrometheusMetrics(await metricsResult.value.text()));
        setMetricsError(null);
        setUpdatedAt(new Date());
      } else {
        setMetricsError('Metrics are unavailable. Check that the backend is reachable.');
      }

      if (!selectedTunnelId) {
        setTunnelHealth(null);
        setTunnelError(null);
        return;
      }

      try {
        const response = await fetch(
          `/api/tunnel-health?sid=${encodeURIComponent(selectedTunnelId)}`,
          { cache: 'no-store' },
        );
        const data = await response.json();
        if (!active) return;
        if (!response.ok && response.status !== 503) {
          throw new Error(data.error || 'Unable to load tunnel health.');
        }
        setTunnelHealth(data);
        setTunnelError(response.ok ? null : 'Tunnel is disconnected.');
      } catch (error) {
        if (!active) return;
        setTunnelHealth(null);
        setTunnelError(error instanceof Error ? error.message : 'Unable to load tunnel health.');
      }
    };

    void refresh();
    const interval = window.setInterval(() => void refresh(), 5_000);
    return () => {
      active = false;
      window.clearInterval(interval);
    };
  }, [selectedTunnelId]);

  const requestErrors = metrics?.tunly_request_errors_total ?? 0;
  const requestCount = metrics?.tunly_requests_total ?? 0;
  const errorRate = requestCount > 0 ? (requestErrors / requestCount) * 100 : 0;
  const averageLatency =
    metrics && metrics.tunly_request_latency_count > 0
      ? (metrics.tunly_request_latency_sum / metrics.tunly_request_latency_count) * 1_000
      : 0;

  const requestBars: MetricBarItem[] = [
    {
      label: 'Requests',
      value: requestCount,
      displayValue: formatNumber(requestCount),
      color: 'bg-blue-500',
    },
    {
      label: '5xx errors',
      value: requestErrors,
      displayValue: formatNumber(requestErrors),
      color: 'bg-red-500',
    },
    {
      label: 'Rate limited',
      value: metrics?.tunly_rate_limited_total ?? 0,
      displayValue: formatNumber(metrics?.tunly_rate_limited_total ?? 0),
      color: 'bg-amber-500',
    },
    {
      label: 'Auth failures',
      value: metrics?.tunly_auth_failures_total ?? 0,
      displayValue: formatNumber(metrics?.tunly_auth_failures_total ?? 0),
      color: 'bg-violet-500',
    },
  ];

  const trafficBars: MetricBarItem[] = [
    {
      label: 'Inbound',
      value: metrics?.tunly_bytes_in_total ?? 0,
      displayValue: formatBytes(metrics?.tunly_bytes_in_total ?? 0),
      color: 'bg-cyan-500',
    },
    {
      label: 'Outbound',
      value: metrics?.tunly_bytes_out_total ?? 0,
      displayValue: formatBytes(metrics?.tunly_bytes_out_total ?? 0),
      color: 'bg-emerald-500',
    },
  ];

  return (
    <section className="space-y-6" aria-label="Health and metrics">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <div className={cardClass}>
          <p className="text-sm font-medium text-slate-500 dark:text-slate-400">Server health</p>
          <p className="mt-2 flex items-center gap-2 text-xl font-bold text-slate-900 dark:text-white">
            <span
              className={`h-3 w-3 rounded-full ${
                serverHealth?.status === 'ok' ? 'bg-emerald-500' : 'bg-red-500'
              }`}
            />
            {serverHealth?.status === 'ok' ? 'Healthy' : healthError ? 'Unavailable' : 'Checking'}
          </p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
            {healthError ?? `${serverHealth?.active_tunnels ?? 0} connected tunnels`}
          </p>
        </div>
        <div className={cardClass}>
          <p className="text-sm font-medium text-slate-500 dark:text-slate-400">Server uptime</p>
          <p className="mt-2 text-xl font-bold text-slate-900 dark:text-white">
            {serverHealth ? formatDuration(serverHealth.uptime_secs) : '—'}
          </p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">Since last restart</p>
        </div>
        <div className={cardClass}>
          <p className="text-sm font-medium text-slate-500 dark:text-slate-400">Average latency</p>
          <p className="mt-2 text-xl font-bold text-slate-900 dark:text-white">
            {metrics ? `${averageLatency.toFixed(1)} ms` : '—'}
          </p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">All proxied requests</p>
        </div>
        <div className={cardClass}>
          <p className="text-sm font-medium text-slate-500 dark:text-slate-400">5xx error rate</p>
          <p className="mt-2 text-xl font-bold text-slate-900 dark:text-white">
            {metrics ? `${errorRate.toFixed(2)}%` : '—'}
          </p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
            {formatNumber(requestErrors)} of {formatNumber(requestCount)} requests
          </p>
        </div>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <div className={cardClass}>
          <h3 className="mb-5 text-lg font-bold text-slate-900 dark:text-white">
            Request activity
          </h3>
          {metricsError ? (
            <p role="status" className="text-sm text-red-600 dark:text-red-400">
              {metricsError}
            </p>
          ) : (
            <MetricBars items={requestBars} />
          )}
        </div>
        <div className={cardClass}>
          <h3 className="mb-5 text-lg font-bold text-slate-900 dark:text-white">Traffic volume</h3>
          {metricsError ? (
            <p role="status" className="text-sm text-red-600 dark:text-red-400">
              {metricsError}
            </p>
          ) : (
            <MetricBars items={trafficBars} />
          )}
        </div>
      </div>

      <div className={cardClass}>
        <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h3 className="text-lg font-bold text-slate-900 dark:text-white">Tunnel health</h3>
            <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
              Health checks refresh every 5 seconds.
            </p>
          </div>
          <select
            aria-label="Select tunnel to inspect"
            className="rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 dark:border-slate-700 dark:bg-slate-950 dark:text-white"
            value={selectedTunnelId}
            onChange={(event) => setSelectedTunnelId(event.target.value)}
            disabled={tunnels.length === 0}
          >
            {tunnels.length === 0 ? (
              <option value="">No active tunnels</option>
            ) : (
              tunnels.map((tunnel) => (
                <option key={tunnel.session_id} value={tunnel.session_id}>
                  {tunnel.session_id.slice(0, 16)}
                </option>
              ))
            )}
          </select>
        </div>

        {tunnelError ? (
          <p role="status" className="mt-5 text-sm text-amber-700 dark:text-amber-300">
            {tunnelError}
          </p>
        ) : tunnelHealth ? (
          <div className="mt-5 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <div>
              <p className="text-xs uppercase text-slate-500 dark:text-slate-400">Connection</p>
              <p className="mt-1 font-semibold text-slate-900 dark:text-white">
                {tunnelHealth.connection_state}
              </p>
            </div>
            <div>
              <p className="text-xs uppercase text-slate-500 dark:text-slate-400">Tunnel uptime</p>
              <p className="mt-1 font-semibold text-slate-900 dark:text-white">
                {formatDuration(tunnelHealth.uptime_secs)}
              </p>
            </div>
            <div>
              <p className="text-xs uppercase text-slate-500 dark:text-slate-400">Last seen</p>
              <p className="mt-1 font-semibold text-slate-900 dark:text-white">
                {tunnelHealth.last_seen_secs_ago}s ago
              </p>
            </div>
            <div>
              <p className="text-xs uppercase text-slate-500 dark:text-slate-400">Recent errors</p>
              <p className="mt-1 font-semibold text-slate-900 dark:text-white">
                {(tunnelHealth.error_rate * 100).toFixed(1)}% of {tunnelHealth.sampled_requests}
              </p>
            </div>
          </div>
        ) : (
          <p className="mt-5 text-sm text-slate-500 dark:text-slate-400">
            {selectedTunnelId ? 'Loading tunnel health…' : 'Start a tunnel to see its health.'}
          </p>
        )}
      </div>

      <p className="text-right text-xs text-slate-500 dark:text-slate-400">
        {updatedAt ? `Metrics updated ${updatedAt.toLocaleTimeString()}` : 'Loading metrics…'}
      </p>
    </section>
  );
}
