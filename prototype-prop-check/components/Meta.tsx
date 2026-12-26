// PROTOTYPE. A prop typed `unknown`: any serializable value is accepted, shape unchecked.
export default function Meta({ data }: { data: unknown }) {
  return <pre>{JSON.stringify(data)}</pre>;
}
