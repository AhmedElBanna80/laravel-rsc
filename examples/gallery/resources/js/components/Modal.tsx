import { useRouter } from 'inertia-rsc/navigation';
import { useEffect, useRef, type ReactNode } from 'react';

/** What a link opens over the page. Closing it goes back to the address of the page. */
export default function Modal({ title, children }: { title: string; children: ReactNode }) {
  const router = useRouter();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const { current } = dialog;
    current?.showModal();
    return () => current?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        router.back();
      }}
    >
      <button onClick={() => router.back()}>Close</button>
      {children}
    </dialog>
  );
}
