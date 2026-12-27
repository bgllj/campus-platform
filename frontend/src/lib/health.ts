import { readData } from './api'

export async function checkReadiness(): Promise<void> {
  const data = await readData('/api/v1/health/ready')
  if (!data || typeof data !== 'object' || !('status' in data) || data.status !== 'ok') {
    throw new Error('Invalid readiness response')
  }
}
