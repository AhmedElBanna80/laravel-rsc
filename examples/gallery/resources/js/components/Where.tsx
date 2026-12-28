import Link from 'inertia-rsc/link';
import { useParams, usePathname, useRouter, useSearchParams, useSelectedLayoutSegments } from 'inertia-rsc/navigation';

export default function Where() {
  const router = useRouter();
  const where = {
    path: usePathname(),
    params: useParams(),
    query: Object.fromEntries(useSearchParams()),
    segments: useSelectedLayoutSegments('/tour'),
  };
  return (
    <>
      <pre className="where">{JSON.stringify(where)}</pre>
      <button onClick={() => router.push('/tour/outside/garden?a=1', { scroll: false })}>Push</button>
      <button onClick={() => router.replace('/tour/outside/shed')}>Replace</button>
      <button onClick={() => router.back()}>Back</button>
      <Link href="/tour/inside/cellar" onNavigate={(event) => event.preventDefault()}>
        Locked
      </Link>
    </>
  );
}
