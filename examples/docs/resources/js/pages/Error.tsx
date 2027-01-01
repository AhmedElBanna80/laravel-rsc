import { Head, Link } from '@inertiajs/react';

/** Also `404.html`, when the site is written as files. `home`: where the host has the site. */
export default function Error({ error, home }: { error: { status: number; message: string }; home: string }) {
  return (
    <article className="error">
      <Head title={error.message} />
      <h1>{error.message}</h1>
      <p><Link href={home}>To the first page</Link></p>
    </article>
  );
}
