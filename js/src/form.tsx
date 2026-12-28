// `<Form action="/search">` for `.rsx` files, like `next/form`: its fields go into the
// address, without loading the document. To change something, use an action in a `<form>`.

import { Form as InertiaForm } from '@inertiajs/react';
import type { ComponentProps, ReactNode } from 'react';

export type FormProps = Omit<ComponentProps<'form'>, 'action' | 'method' | 'children'> & {
  action: string;
  children?: ReactNode;
  replace?: boolean;
  preserveScroll?: boolean;
  preserveState?: boolean;
};

export default function Form({ replace, preserveScroll, preserveState, ...form }: FormProps) {
  const options = {
    ...(replace !== undefined && { replace }),
    ...(preserveScroll !== undefined && { preserveScroll }),
    ...(preserveState !== undefined && { preserveState }),
  };
  return <InertiaForm {...(form as ComponentProps<typeof InertiaForm>)} method="get" options={options} />;
}
