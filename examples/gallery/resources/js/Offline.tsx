import { useOffline } from 'inertia-rsc/offline';

export default function Offline() {
  return useOffline() ? <p role="status">You are offline.</p> : null;
}
