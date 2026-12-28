import { useLinkStatus } from 'inertia-rsc/navigation';

export default function Pending() {
  return useLinkStatus().pending ? <span className="pending"> …</span> : null;
}
